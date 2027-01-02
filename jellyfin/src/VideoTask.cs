using System.Diagnostics;
using System.Globalization;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Xml.Linq;
using MediaBrowser.Common.Configuration;
using MediaBrowser.Controller.Library;
using MediaBrowser.Controller.MediaEncoding;
using MediaBrowser.Model.Configuration;
using MediaBrowser.Model.Entities;
using MediaBrowser.Model.Tasks;
using Microsoft.Extensions.Logging;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>
/// Makes a video of every karaoke song: the music without vocals and the lyrics in the picture.
/// Apps for televisions and phones cannot show pages of plugins, but all of them play videos.
/// </summary>
public class VideoTask(
    KaraokeClient karaoke,
    ILibraryManager library,
    IMediaEncoder encoder,
    IApplicationPaths paths,
    ILogger<VideoTask> logger) : IScheduledTask
{
    /// <summary>Raise it when videos look different, so that they are made again.</summary>
    private const int Look = 1;

    /// <summary>The same for duets only.</summary>
    private const string DuetLook = "\nduet 2";
    private const long SpareBytes = 2L << 30;
    private static readonly TimeSpan _checkAgain = TimeSpan.FromHours(20);

    /// <inheritdoc />
    public string Name => "Make karaoke videos";

    /// <inheritdoc />
    public string Key => "KaraokeAnythingVideos";

    /// <inheritdoc />
    public string Description => "Makes videos of the songs in Karaoke Anything, for every Jellyfin app.";

    /// <inheritdoc />
    public string Category => "Library";

    /// <inheritdoc />
    public IEnumerable<TaskTriggerInfo> GetDefaultTriggers() =>
        [new TaskTriggerInfo { Type = TaskTriggerInfoType.IntervalTrigger, IntervalTicks = TimeSpan.FromHours(1).Ticks }];

    /// <inheritdoc />
    public async Task ExecuteAsync(IProgress<double> progress, CancellationToken cancellationToken)
    {
        var config = Plugin.Instance?.Configuration;
        if (config is not { MakeVideos: true } || !KaraokeClient.IsConfigured)
        {
            return;
        }

        var songs = await karaoke.SongsAsync(cancellationToken).ConfigureAwait(false);
        var folder = string.IsNullOrWhiteSpace(config.VideoFolder) ? Path.Combine(paths.DataPath, "karaoke-videos") : config.VideoFolder.Trim();
        Directory.CreateDirectory(folder);
        var list = Path.Combine(folder, "karaoke-videos.json");
        var made = File.Exists(list)
            ? JsonSerializer.Deserialize<Dictionary<string, Made>>(await File.ReadAllTextAsync(list, cancellationToken).ConfigureAwait(false)) ?? []
            : [];
        var changed = await RemoveOldAsync(folder, made, songs, cancellationToken).ConfigureAwait(false);

        for (var i = 0; i < songs.Count; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            progress.Report(100d * i / songs.Count);
            var song = songs[i];
            var old = made.GetValueOrDefault(song.Id);
            var there = old is not null && File.Exists(Path.Combine(folder, old.File + ".mp4"));
            var stamp = Stamp(song, config.VideoBackground);
            if (there && old!.Song == stamp && DateTime.UtcNow - old.Checked < _checkAgain)
            {
                continue;
            }

            if (new DriveInfo(Path.GetFullPath(folder)).AvailableFreeSpace < SpareBytes)
            {
                logger.LogWarning("Less than 2 GB are free in {Folder}, so no more karaoke videos are made", folder);
                break;
            }

            try
            {
                var lines = await karaoke.LyricsAsync(song.Id, cancellationToken).ConfigureAwait(false);
                if (lines.Count == 0)
                {
                    continue;
                }

                var lyrics = Subtitles.Write(song.Title, song.Artist, lines);
                var words = Hash(lyrics);
                if (there && old!.Song == stamp && old.Lyrics == words)
                {
                    made[song.Id] = old with { Checked = DateTime.UtcNow };
                }
                else
                {
                    var name = FreeName(song, made);
                    await MakeAsync(song, lyrics, Path.Combine(folder, name), config.VideoBackground, cancellationToken).ConfigureAwait(false);
                    if (old is not null && old.File != name)
                    {
                        Delete(folder, old.File);
                    }

                    made[song.Id] = new Made(name, stamp, words, DateTime.UtcNow);
                    changed = true;
                    logger.LogInformation("Made the karaoke video {Name}", name);
                }

                await File.WriteAllTextAsync(list, JsonSerializer.Serialize(made), CancellationToken.None).ConfigureAwait(false);
            }
            catch (Exception e) when (e is not OperationCanceledException || !cancellationToken.IsCancellationRequested)
            {
                logger.LogError(e, "No karaoke video of {Title}", song.Title);
            }
        }

        if (made.Count > 0)
        {
            await AddLibraryAsync(folder, changed).ConfigureAwait(false);
        }

        progress.Report(100);
    }

    /// <summary>Only files this task made, and only when the karaoke server says that the song is gone.</summary>
    private async Task<bool> RemoveOldAsync(string folder, Dictionary<string, Made> made, IReadOnlyList<Song> songs, CancellationToken cancel)
    {
        var any = false;
        foreach (var id in made.Keys.Except(songs.Select(s => s.Id)).ToList())
        {
            using var answer = await karaoke.SendAsync($"songs/{Uri.EscapeDataString(id)}", null, cancel).ConfigureAwait(false);
            if (answer.StatusCode == HttpStatusCode.NotFound)
            {
                Delete(folder, made[id].File);
                made.Remove(id);
                any = true;
            }
        }

        if (any)
        {
            await File.WriteAllTextAsync(Path.Combine(folder, "karaoke-videos.json"), JsonSerializer.Serialize(made), cancel).ConfigureAwait(false);
        }

        return any;
    }

    private async Task MakeAsync(Song song, string lyrics, string target, string background, CancellationToken cancel)
    {
        var work = Path.Combine(paths.CachePath, "karaoke-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(work);
        try
        {
            await File.WriteAllTextAsync(Path.Combine(work, "lyrics.ass"), lyrics, new UTF8Encoding(false), cancel).ConfigureAwait(false);
            var music = song.Music ?? throw new InvalidDataException("The song has no music");
            await FetchAsync(song, music, work, "music", cancel).ConfigureAwait(false);
            if (song.Singer is { } singer)
            {
                await FetchAsync(song, singer, work, "singer", cancel).ConfigureAwait(false);
            }

            if (song.Cover is { } cover)
            {
                await FetchAsync(song, cover, work, "cover", cancel).ConfigureAwait(false);
            }

            // A video with its own lyrics in the picture would show them twice.
            var video = background == "video" && !song.HideLyrics ? song.Video : null;
            if (video is not null)
            {
                await FetchAsync(song, video, work, "video", cancel).ConfigureAwait(false);
            }

            const string Fill = "force_original_aspect_ratio=increase:flags=bicubic";
            List<string> input;
            string picture;
            if (video is not null)
            {
                input = ["-i", "video"];
                picture = $"[0:v]scale=1920:1080:{Fill},crop=1920:1080,fps=30,setsar=1,tpad=stop=-1:stop_mode=clone,colorchannelmixer=rr=.55:gg=.55:bb=.55";
            }
            else if (song.Cover is not null && background != "black")
            {
                // Small and large again is a soft blur that costs nothing.
                await RunAsync(work, ["-i", "cover", "-frames:v", "1", "-vf", $"scale=32:18:{Fill},crop=32:18,scale=1920:1080:flags=bicubic,setsar=1,format=rgb24,colorchannelmixer=rr=.5:gg=.5:bb=.5", "back.png"], cancel).ConfigureAwait(false);
                input = ["-loop", "1", "-framerate", "30", "-i", "back.png"];
                picture = "[0:v]setsar=1";
            }
            else
            {
                input = ["-f", "lavfi", "-i", background == "black" ? "color=c=black:s=1920x1080:r=30" : "gradients=s=1920x1080:r=30:c0=0x1b1040:c1=0x0b3a5a:c2=0x3a0f4a:n=3:speed=0.004:x0=0:y0=0:x1=1920:y1=1080:seed=7"];
                picture = "[0:v]setsar=1";
            }

            input.AddRange(["-i", "music"]);
            var filter = picture + ",format=yuv420p,ass=lyrics.ass[v]";
            List<string> sound = ["-map", "1:a:0"];
            if (song.Singer is not null)
            {
                input.AddRange(["-i", "singer"]);
                filter += ";[1:a:0][2:a:0]amix=inputs=2:normalize=0:duration=first,alimiter=level=0[both]";
                sound.AddRange(["-map", "[both]"]);
            }

            await RunAsync(
                work,
                [
                    .. input, "-filter_complex", filter, "-map", "[v]", .. sound,
                    "-t", (song.DurationMs / 1000).ToString("0.###", CultureInfo.InvariantCulture),
                    "-c:v", "libx264", "-preset", "veryfast", "-crf", "22", "-g", "90", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", "-b:a", "192k", "-ac", "2", "-ar", "48000",
                    "-metadata:s:a:0", "title=Karaoke", "-metadata:s:a:0", "handler_name=Karaoke",
                    .. song.Singer is null ? Array.Empty<string>() : ["-metadata:s:a:1", "title=With singer", "-metadata:s:a:1", "handler_name=With singer", "-disposition:a:1", "0"],
                    "-metadata", $"title={song.Title}", "-metadata", $"artist={song.Artist}",
                    "-movflags", "+faststart", "out.mp4",
                ],
                cancel).ConfigureAwait(false);
            if (song.Cover is not null)
            {
                await RunAsync(work, ["-i", "cover", "-frames:v", "1", "-vf", "scale='min(1000,iw)':-2", "poster.jpg"], cancel).ConfigureAwait(false);
                File.Move(Path.Combine(work, "poster.jpg"), target + "-poster.jpg", true);
            }

            var about = new XElement("musicvideo", new XElement("title", song.Title), new XElement("artist", song.Artist), song.Album is null ? null : new XElement("album", song.Album));
            await File.WriteAllTextAsync(target + ".nfo", about.ToString(), cancel).ConfigureAwait(false);
            // The cache may be on another disk. Jellyfin must not find half a video.
            File.Move(Path.Combine(work, "out.mp4"), target + ".part", true);
            File.Move(target + ".part", target + ".mp4", true);
        }
        finally
        {
            Directory.Delete(work, true);
        }
    }

    private async Task FetchAsync(Song song, Asset asset, string work, string name, CancellationToken cancel)
    {
        using var answer = await karaoke.SendAsync($"songs/{Uri.EscapeDataString(song.Id)}/files/{Uri.EscapeDataString(asset.Path)}", null, cancel).ConfigureAwait(false);
        answer.EnsureSuccessStatusCode();
        var file = File.Create(Path.Combine(work, name));
        await using (file.ConfigureAwait(false))
        {
            await answer.Content.CopyToAsync(file, cancel).ConfigureAwait(false);
        }
    }

    private async Task RunAsync(string work, IEnumerable<string> arguments, CancellationToken cancel)
    {
        var start = new ProcessStartInfo(encoder.EncoderPath) { WorkingDirectory = work, RedirectStandardError = true, UseShellExecute = false, CreateNoWindow = true };
        foreach (var a in new[] { "-hide_banner", "-nostdin", "-loglevel", "error", "-y" }.Concat(arguments))
        {
            start.ArgumentList.Add(a);
        }

        using var process = Process.Start(start) ?? throw new InvalidOperationException("The encoder did not start");
        try
        {
            // Somebody may be watching a film.
            process.PriorityClass = ProcessPriorityClass.BelowNormal;
        }
        catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            logger.LogDebug(e, "The encoder keeps its priority");
        }

        try
        {
            var errors = await process.StandardError.ReadToEndAsync(cancel).ConfigureAwait(false);
            await process.WaitForExitAsync(cancel).ConfigureAwait(false);
            if (process.ExitCode != 0)
            {
                throw new InvalidOperationException($"The encoder stopped with {process.ExitCode}: {errors[..Math.Min(errors.Length, 2000)]}");
            }
        }
        catch (OperationCanceledException)
        {
            process.Kill(true);
            await process.WaitForExitAsync(CancellationToken.None).ConfigureAwait(false);
            throw;
        }
    }

    private async Task AddLibraryAsync(string folder, bool changed)
    {
        var full = Path.TrimEndingDirectorySeparator(Path.GetFullPath(folder));
        if (library.GetVirtualFolders().Any(f => f.Locations.Any(l => Path.TrimEndingDirectorySeparator(l) == full)))
        {
            if (changed)
            {
                library.QueueLibraryScan();
            }

            return;
        }

        // Names and pictures are already there; searching the web would only replace them.
        var options = new LibraryOptions
        {
            PathInfos = [new MediaPathInfo(full)],
            EnableRealtimeMonitor = true,
            TypeOptions = [new TypeOptions { Type = "MusicVideo", ImageFetchers = ["Screen Grabber"] }],
        };
        await library.AddVirtualFolder("Karaoke", CollectionTypeOptions.musicvideos, options, true).ConfigureAwait(false);
    }

    private static string FreeName(Song song, Dictionary<string, Made> made)
    {
        var bad = Path.GetInvalidFileNameChars().Concat("<>:\"/\\|?*").ToHashSet();
        var name = new string($"{song.Artist} - {song.Title}".Select(c => bad.Contains(c) || char.IsControl(c) ? '_' : c).ToArray());
        name = name[..Math.Min(name.Length, 80)].Trim(' ', '.');
        return made.Any(m => m.Key != song.Id && string.Equals(m.Value.File, name, StringComparison.OrdinalIgnoreCase)) ? $"{name} ({song.Id})" : name;
    }

    private static void Delete(string folder, string name)
    {
        foreach (var end in new[] { ".mp4", ".nfo", "-poster.jpg" })
        {
            File.Delete(Path.Combine(folder, name + end));
        }
    }

    private static string Stamp(Song s, string background) => Hash(string.Join('\n', Look, background, s.Title, s.Artist, s.Album, s.DurationMs, s.HideLyrics, s.Music, s.Singer, s.Cover, s.Video) + (s.Parts > 1 ? DuetLook : string.Empty));

    private static string Hash(string text) => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(text)));

    private sealed record Made(string File, string Song, string Lyrics, DateTime Checked);
}
