using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>A file of a song.</summary>
public sealed record Asset(string Path, double Bytes);

/// <summary>Where a song came from.</summary>
public sealed record Source(string? Platform, [property: JsonPropertyName("external_id")] string? ExternalId);

/// <summary>How far a song is prepared.</summary>
public sealed record Readiness(bool Playable, bool Lyrics);

/// <summary>A song of the karaoke server.</summary>
public sealed record Song(
    string Id,
    string Title,
    string Artist,
    string? Album,
    [property: JsonPropertyName("duration_ms")] double DurationMs,
    string? Color,
    Source Source,
    Readiness Readiness,
    Dictionary<string, Asset> Stems,
    Asset? Cover,
    Asset? Video,
    [property: JsonPropertyName("hide_lyrics")] bool HideLyrics,
    bool Away,
    int Parts = 1)
{
    /// <summary>Gets the music without vocals. A song with only the original has no such track.</summary>
    public Asset? Music => Stems.GetValueOrDefault("instrumental") ?? Stems.GetValueOrDefault("original");

    /// <summary>Gets the vocals. Most songs have the lead without the backing vocals, older ones only both together.</summary>
    public Asset? Singer => Stems.ContainsKey("instrumental") ? Stems.GetValueOrDefault("lead") ?? Stems.GetValueOrDefault("vocals") : null;
}

/// <summary>One page of the song list.</summary>
public sealed record SongPage(List<Song> Items, [property: JsonPropertyName("next_cursor")] string? NextCursor);

/// <summary>A word, or one character in Chinese, Japanese and Korean.</summary>
public sealed record Word(
    string Text,
    [property: JsonPropertyName("start_ms")] long StartMs,
    [property: JsonPropertyName("end_ms")] long EndMs,
    string? Ruby);

/// <summary>A line of lyrics.</summary>
public sealed record Line(
    [property: JsonPropertyName("start_ms")] long StartMs,
    [property: JsonPropertyName("end_ms")] long EndMs,
    string? Part,
    bool Background,
    List<Word> Tokens);

/// <summary>The timed lyrics of a song.</summary>
public sealed record Chart(List<Line> Lines, [property: JsonPropertyName("offset_ms")] long OffsetMs);

/// <summary>Talks to the karaoke server.</summary>
public sealed class KaraokeClient(IHttpClientFactory factory) : IDisposable
{
    private static readonly JsonSerializerOptions _json = new(JsonSerializerDefaults.Web);
    private static readonly TimeSpan _fresh = TimeSpan.FromMinutes(1);
    private readonly SemaphoreSlim _lock = new(1, 1);
    private List<Song> _songs = [];
    private string _songsOf = string.Empty;
    private DateTime _readAt;

    private static PluginConfiguration Config => Plugin.Instance?.Configuration ?? new PluginConfiguration();

    /// <summary>Gets a value indicating whether an address has been entered.</summary>
    public static bool IsConfigured =>
        Uri.TryCreate(Config.ServerUrl, UriKind.Absolute, out var u) && (u.Scheme == Uri.UriSchemeHttp || u.Scheme == Uri.UriSchemeHttps);

    /// <inheritdoc />
    public void Dispose() => _lock.Dispose();

    /// <summary>All songs that can be sung. The list is kept for a minute, because Jellyfin asks once per song.</summary>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>The songs.</returns>
    public async Task<IReadOnlyList<Song>> SongsAsync(CancellationToken cancel)
    {
        if (!IsConfigured)
        {
            return [];
        }

        await _lock.WaitAsync(cancel).ConfigureAwait(false);
        try
        {
            var of = Config.ServerUrl + "\n" + Config.Token;
            if (_songsOf == of && DateTime.UtcNow - _readAt < _fresh)
            {
                return _songs;
            }

            var all = new List<Song>();
            string? cursor = null;
            do
            {
                var page = await GetAsync<SongPage>($"songs?sort=title&limit=200&cursor={cursor}", cancel).ConfigureAwait(false);
                all.AddRange(page.Items.Where(s => s.Readiness.Playable && s.Readiness.Lyrics && !s.Away));
                cursor = page.NextCursor;
            }
            while (cursor is not null);
            (_songs, _songsOf, _readAt) = (all, of, DateTime.UtcNow);
            return all;
        }
        finally
        {
            _lock.Release();
        }
    }

    /// <summary>The lyrics of a song, with the correction the user made already applied.</summary>
    /// <param name="id">Song.</param>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>Lines in the order they are sung.</returns>
    public async Task<List<Line>> LyricsAsync(string id, CancellationToken cancel)
    {
        var chart = await GetAsync<Chart>($"songs/{Uri.EscapeDataString(id)}/chart", cancel).ConfigureAwait(false);
        long At(long ms) => Math.Max(0, ms + chart.OffsetMs);
        return chart.Lines
            .Where(l => l.Tokens.Count > 0)
            .Select(l => l with
            {
                StartMs = At(l.StartMs),
                EndMs = At(l.EndMs),
                Tokens = l.Tokens.Select(t => t with { StartMs = At(t.StartMs), EndMs = At(t.EndMs) }).ToList(),
            })
            .OrderBy(l => l.StartMs)
            .ToList();
    }

    /// <summary>Sends a GET request. The caller disposes the answer.</summary>
    /// <param name="path">Path below /api/v1.</param>
    /// <param name="range">Range header of the browser.</param>
    /// <param name="cancel">Cancellation.</param>
    /// <returns>The answer, of which only the headers have been read.</returns>
    public async Task<HttpResponseMessage> SendAsync(string path, string? range, CancellationToken cancel)
    {
        using var request = new HttpRequestMessage(HttpMethod.Get, $"{Config.ServerUrl.TrimEnd('/')}/api/v1/{path}");
        if (!string.IsNullOrWhiteSpace(Config.Token))
        {
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", Config.Token.Trim());
        }

        if (!string.IsNullOrEmpty(range))
        {
            request.Headers.TryAddWithoutValidation("Range", range);
        }

        return await factory.CreateClient().SendAsync(request, HttpCompletionOption.ResponseHeadersRead, cancel).ConfigureAwait(false);
    }

    private async Task<T> GetAsync<T>(string path, CancellationToken cancel)
    {
        using var answer = await SendAsync(path, null, cancel).ConfigureAwait(false);
        answer.EnsureSuccessStatusCode();
        return await answer.Content.ReadFromJsonAsync<T>(_json, cancel).ConfigureAwait(false)
            ?? throw new JsonException("The karaoke server sent an empty answer");
    }
}
