using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using OddSnap.Services;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>Reads text with Vision, which is also what Live Text uses.</summary>
internal sealed unsafe class MacTextReader(string language) : ITextReader
{
    private static readonly Lazy<IReadOnlyList<string>> Known = new(() => Pool<IReadOnlyList<string>>(() =>
    {
        var request = New(Class("VNRecognizeTextRequest", "Vision"));
        nint error = 0;
        var languages = Items(Send(request, "supportedRecognitionLanguagesAndReturnError:", (nint)(&error))).Select(name => Text(name)!).ToList();
        Release(request);
        return languages;
    }));

    public static IReadOnlyList<string> Languages() => Known.Value;

    public string LanguageTag => language;
    public bool IsRightToLeft => language.Split('-')[0] is "ar" or "ars" or "he" or "fa" or "ur";
    public int MaxImageDimension => 16384;

    public Task<ReadText> ReadAsync(Bitmap picture, ref byte[] staging)
    {
        using var file = new MemoryStream();
        picture.Save(file, ImageFormat.Png);
        var (data, width, height) = (file.ToArray(), picture.Width, picture.Height);
        return Task.Run(() => Pool(() => Read(data, width, height)));
    }

    private ReadText Read(byte[] picture, int width, int height)
    {
        nint data;
        fixed (byte* bytes = picture)
            data = Send(Class("NSData", "Foundation"), "dataWithBytes:length:", (nint)bytes, picture.Length);
        var request = New(Class("VNRecognizeTextRequest", "Vision"));
        var handler = Send(Send(Class("VNImageRequestHandler", "Vision"), "alloc"), "initWithData:options:", data, Send(Class("NSDictionary", "Foundation"), "dictionary"));
        try
        {
            Send(request, "setRecognitionLevel:", 0);
            Send(request, "setUsesLanguageCorrection:", true);
            Send(request, "setRecognitionLanguages:", List([Text(language), .. Known.Value.Where(other => other != language && other.StartsWith("en", StringComparison.Ordinal)).Take(1).Select(Text)]));
            nint error = 0;
            if (!PerformRequests(handler, List(request), &error))
                throw new InvalidOperationException(Problem(error));

            var lines = new List<ReadLine>();
            foreach (var found in Items(Send(request, "results")))
            {
                var best = Send(Send(found, "topCandidates:", 1), "firstObject");
                if (best == 0 || Text(Send(best, "string")) is not { Length: > 0 } text)
                    continue;
                var words = new List<ReadWord>();
                foreach (var (start, length) in Words(text))
                {
                    var box = Send(best, "boundingBoxForRange:error:", new ObjC.Range(start, length), &error);
                    // Counts from the bottom, and the whole picture is 1.
                    var area = Bounds(box != 0 ? box : found, "boundingBox");
                    words.Add(new ReadWord(text.Substring(start, length), new RectangleD(area.X * width, (1 - area.Y - area.Height) * height, area.Width * width, area.Height * height)));
                }

                lines.Add(new ReadLine(text, words));
            }

            return new ReadText(string.Join('\n', lines.Select(line => line.Text)), lines);
        }
        finally
        {
            Release(handler);
            Release(request);
        }
    }

    private static bool PerformRequests(nint handler, nint requests, nint* error) => (byte)Send(handler, "performRequests:error:", requests, (nint)error) != 0;

    internal static IEnumerable<(int Start, int Length)> Words(string text)
    {
        for (int start = 0; start < text.Length;)
        {
            if (char.IsWhiteSpace(text[start]))
            {
                start++;
                continue;
            }

            int end = start;
            while (end < text.Length && !char.IsWhiteSpace(text[end]))
                end++;
            yield return (start, end - start);
            start = end;
        }
    }
}
