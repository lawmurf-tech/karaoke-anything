using System.Globalization;
using System.Text;

namespace Jellyfin.Plugin.KaraokeAnything;

/// <summary>Draws karaoke lyrics as ASS subtitles, which the encoder burns into the picture.</summary>
internal static class Subtitles
{
    /// <summary>Full-width characters count as two.</summary>
    private const int RowUnits = 40;
    private const int RowsPerPage = 4;
    private const int Lead = 2500;
    private const int Pause = 5000;

    /// <summary>Writes the subtitles of a song for a picture of 1920 × 1080.</summary>
    /// <param name="title">Title.</param>
    /// <param name="artist">Artist.</param>
    /// <param name="lines">Lines in the order they are sung.</param>
    /// <returns>The file.</returns>
    public static string Write(string title, string artist, IReadOnlyList<Line> lines)
    {
        var parts = lines.Where(l => !l.Background).Select(l => l.Part).Where(p => p is not null).Distinct().ToList();
        var duet = parts.Count > 1;
        var all = parts.Count(p => p != "all") > 2 ? "Everyone" : "Together";
        var ass = new StringBuilder("""
            [Script Info]
            ScriptType: v4.00+
            PlayResX: 1920
            PlayResY: 1080
            WrapStyle: 2
            ScaledBorderAndShadow: yes

            [V4+ Styles]
            Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
            Style: K,Noto Sans CJK JP,92,&H00FFFFFF,&H00FFFFFF,&H00180C10,&H80000000,-1,0,0,0,100,100,0,0,1,5,0,5,40,40,40,1

            [Events]
            Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text

            """.ReplaceLineEndings("\n"));
        void Event(int layer, long from, long to, string text)
        {
            if (to > from)
            {
                ass.Append(CultureInfo.InvariantCulture, $"Dialogue: {layer},{Clock(from)},{Clock(to)},K,,0,0,0,,{text}\n");
            }
        }

        var pages = Pages(lines.SelectMany(Rows).OrderBy(r => r.Start).ToList());
        var free = 0L;
        string? singing = null;
        for (var p = 0; p < pages.Count; p++)
        {
            var page = pages[p];
            var start = page.Min(r => r.Start);
            var end = page.Max(r => r.End);
            var to = p + 1 < pages.Count ? Math.Min(end + 800, Math.Max(end, pages[p + 1].Min(r => r.Start) - 400)) : end + 1500;
            var wait = start - free;
            var from = Math.Max(free, start - (wait >= Pause ? 4000 : Lead));
            if (p == 0 && from >= 1500)
            {
                Event(1, 0, from, $@"{{\pos(960,470)\fs110\fad(300,300)}}{Safe(title)}");
                Event(1, 0, from, $@"{{\pos(960,600)\fs60\fad(300,300)}}{Safe(artist)}");
                if (duet)
                {
                    Event(1, 0, from, $@"{{\pos(960,740)\fs48\fad(300,300)\1c{Color("a", true)}}}Singer 1    {{\1c{Color("b", true)}}}Singer 2{(parts.Contains("all") ? $@"    {{\1c{Color("all", true)}}}{all}" : string.Empty)}");
                }
            }

            int Y(int row) => (int)(600 + ((row - ((page.Count - 1) / 2.0)) * (page.Count > RowsPerPage ? 125 : 150)));
            if (wait >= Pause)
            {
                for (var n = 3; n > 0; n--)
                {
                    Event(1, start - (n * 1000), start - ((n - 1) * 1000), $@"{{\pos(960,{Y(0) - 130})\fs56}}{string.Join(' ', Enumerable.Repeat('●', n))}");
                }
            }

            for (var i = 0; i < page.Count; i++)
            {
                var row = page[i];
                var color = Color(row.Part, duet);
                var size = Math.Clamp(92 * RowUnits / Math.Max(RowUnits, row.Units), 48, 92) * (row.Background ? 3 : 4) / 4;
                var at = $@"\pos(960,{Y(i)})\fs{size}";
                var plain = string.Concat(row.Words.Select(w => Safe(w.Text))).TrimEnd();
                // The glow is a layer of its own, because a blurred border would also blur the letters.
                Event(0, row.Start, row.End + 200, $@"{{{at}\fad(150,200)\1a&HFF&\3c{color}\bord9\blur14}}{plain}");
                Event(1, from, to, $@"{{{at}\fad(250,200)\1c{color}\2c{Waiting(row.Part, duet)}}}{Wipe(row, from)}");
                // Colours alone do not say what they mean. Named whenever it changes, and on every page.
                if (duet && !row.Background && row.Part is not null && (row.Part != singing || i == 0))
                {
                    Event(1, from, to, $@"{{\pos(960,{Y(i) - (size / 2) - 18})\fs32\bord3\fad(250,200)\1c{color}}}{Singer(row.Part, all)}");
                    singing = row.Part;
                }
            }

            free = to;
        }

        return ass.ToString();
    }

    private static string Singer(string part, string all) => part == "all" ? all : $"Singer {char.ToUpperInvariant(part[0]) - 'A' + 1}";

    private static string Wipe(Row row, long from)
    {
        var text = new StringBuilder();
        // Times in the file are hundredths; counting from the start keeps them from drifting.
        var at = Cs(from);
        foreach (var w in row.Words)
        {
            var (a, b) = (Math.Max(at, Cs(w.StartMs)), Math.Max(at, Cs(w.EndMs)));
            if (a > at)
            {
                text.Append(CultureInfo.InvariantCulture, $@"{{\k{a - at}}}");
            }

            text.Append(CultureInfo.InvariantCulture, $@"{{\kf{Math.Max(0, b - a)}}}{Safe(w.Text)}");
            at = Math.Max(a, b);
        }

        return text.ToString();
    }

    private static List<List<Row>> Pages(List<Row> rows)
    {
        var pages = new List<List<Row>>();
        var end = 0L;
        foreach (var row in rows)
        {
            // Rows sung at the same time stay together.
            var fresh = pages.Count == 0 || row.Start - end > Pause
                || (pages[^1].Count >= RowsPerPage && row.Start >= end) || pages[^1].Count >= RowsPerPage + 3;
            if (fresh)
            {
                pages.Add([]);
                end = 0;
            }

            pages[^1].Add(row);
            end = Math.Max(end, row.End);
        }

        return pages;
    }

    /// <summary>Long lines are divided between words into rows of about the same width.</summary>
    private static IEnumerable<Row> Rows(Line line)
    {
        var total = line.Tokens.Sum(t => Units(t.Text));
        var goal = (double)total / ((total + RowUnits - 1) / RowUnits);
        var words = new List<Word>();
        var used = 0;
        foreach (var word in line.Tokens)
        {
            var u = Units(word.Text);
            var boundary = words.Count > 0 && (words[^1].Text.EndsWith(' ') || u >= 2 * word.Text.Trim().Length);
            if (boundary && used + (u / 2.0) > goal)
            {
                yield return new Row(words, used, line.Part, line.Background);
                (words, used) = ([], 0);
            }

            words.Add(word);
            used += u;
        }

        if (words.Count > 0)
        {
            yield return new Row(words, used, line.Part, line.Background);
        }
    }

    private static int Units(string s) => s.Sum(c => c >= 0x1100 ? 2 : 1);

    /// <summary>The colours of the parts are those of the karaoke app. ASS writes blue first.</summary>
    private static string Color(string? part, bool duet) => duet
        ? part switch
        {
            "b" or "f" => "&HA078FF&",
            "c" or "g" => "&H78DC8C&",
            "d" or "h" => "&H508CFF&",
            "all" => "&H50E6FF&",
            _ => "&HFFB45A&",
        }
        : "&H4CB4FF&";

    /// <summary>Words that are not sung yet. In a duet, a pale colour says whose turn is next.</summary>
    private static string Waiting(string? part, bool duet) => duet
        ? part switch
        {
            "b" or "f" => "&HDCC8FF&",
            "c" or "g" => "&HC8F5D2&",
            "d" or "h" => "&HBED7FF&",
            "all" => "&HBEF8FF&",
            _ => "&HFFDCB4&",
        }
        : "&HFFFFFF&";

    private static string Safe(string s) =>
        s.ReplaceLineEndings(" ").Replace('{', '(').Replace('}', ')').Replace('\\', '/');

    private static long Cs(long ms) => (ms + 5) / 10;

    private static string Clock(long ms)
    {
        var c = Cs(ms);
        return string.Create(CultureInfo.InvariantCulture, $"{c / 360000}:{c / 6000 % 60:00}:{c / 100 % 60:00}.{c % 100:00}");
    }

    private sealed record Row(List<Word> Words, int Units, string? Part, bool Background)
    {
        public long Start => Words[0].StartMs;

        public long End => Words.Max(w => w.EndMs);
    }
}
