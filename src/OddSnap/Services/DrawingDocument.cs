using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;
using System.Text.Json;
using System.Text.Json.Serialization;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>A picture before its background was added, and where it went.</summary>
internal sealed record AddedBackdrop(Bitmap Picture, BackdropStyle Look, Rectangle Placement);

/// <summary>A picture and everything drawn on it, still apart, so the drawings can be changed later.</summary>
/// <remarks>
/// What was blacked out is never in here: that becomes part of the picture first. Saved as its own file on this PC,
/// never inside the picture, so sharing a picture does not share what is under the drawings.
/// </remarks>
internal sealed class DrawingDocument : IDisposable
{
    private const string Index = "drawing.json", PictureName = "picture.png", BackdropName = "before-background.png", OriginalName = "original";

    public required Bitmap Picture { get; init; }
    public required Annotation[] Drawings { get; init; }

    /// <summary>Where the picture was on the canvas the drawings were made on. Their positions refer to it.</summary>
    public required Rectangle Shown { get; init; }
    public int NextStepNumber { get; init; } = 1;
    public AddedBackdrop? Backdrop { get; init; }

    /// <summary>The file as it was before it was first replaced, with its extension. Not kept once something was blacked out.</summary>
    public (byte[] File, string Extension)? Original { get; set; }

    private sealed record Stored(Annotation[] Drawings, Rectangle Shown, int NextStepNumber, BackdropStyle? Look, Rectangle Placement, string? OriginalExtension, string? SavedAs);

    public void Write(Stream stream, string? savedAs)
    {
        using var archive = new ZipArchive(stream, ZipArchiveMode.Create, leaveOpen: true);
        AddPicture(archive, PictureName, Picture);
        if (Backdrop is not null)
            AddPicture(archive, BackdropName, Backdrop.Picture);

        var images = new List<Bitmap>();
        string json = JsonSerializer.Serialize(new Stored(Drawings, Shown, NextStepNumber, Backdrop?.Look, Backdrop?.Placement ?? default, Original?.Extension, savedAs), Options(images, null));
        for (int i = 0; i < images.Count; i++)
            AddPicture(archive, $"{i}.png", images[i]);
        if (Original is { } original)
        {
            using var entry = archive.CreateEntry(OriginalName, CompressionLevel.NoCompression).Open();
            entry.Write(original.File);
        }

        using var writer = new StreamWriter(archive.CreateEntry(Index).Open());
        writer.Write(json);
    }

    public static DrawingDocument Read(Stream stream)
    {
        using var archive = new ZipArchive(stream, ZipArchiveMode.Read, leaveOpen: true);
        var images = new List<Bitmap>();
        Bitmap? picture = null, before = null;
        try
        {
            for (int i = 0; archive.GetEntry($"{i}.png") is { } entry; i++)
                images.Add(ReadPicture(entry));
            var stored = JsonSerializer.Deserialize<Stored>(ReadIndex(archive), Options([], images)) ?? throw new InvalidDataException("The drawing is empty.");
            picture = ReadPicture(archive.GetEntry(PictureName) ?? throw new InvalidDataException("The picture is missing."));
            if (stored.Look is not null && archive.GetEntry(BackdropName) is { } plain)
                before = ReadPicture(plain);
            return new DrawingDocument
            {
                Picture = picture,
                Drawings = stored.Drawings,
                Shown = stored.Shown,
                NextStepNumber = Math.Max(1, stored.NextStepNumber),
                Backdrop = before is null ? null : new AddedBackdrop(before, stored.Look!, stored.Placement),
                Original = ReadOriginal(archive, stored),
            };
        }
        catch
        {
            picture?.Dispose();
            before?.Dispose();
            images.ForEach(image => image.Dispose());
            throw;
        }
    }

    /// <summary>The file the document was saved for. Only for cleaning up.</summary>
    public static string? ReadSavedAs(Stream stream)
    {
        using var archive = new ZipArchive(stream, ZipArchiveMode.Read, leaveOpen: true);
        using var json = JsonDocument.Parse(ReadIndex(archive));
        return json.RootElement.TryGetProperty(nameof(Stored.SavedAs), out var path) ? path.GetString() : null;
    }

    /// <summary>The same drawings with another background around the picture.</summary>
    public DrawingDocument WithBackdrop(BackdropStyle look, Bitmap rendered)
    {
        var placement = BackdropRenderer.Place(Picture, look);
        float shown = (float)Shown.Width / Picture.Width;
        var moved = new Rectangle(Shown.X - (int)Math.Round(placement.X * shown), Shown.Y - (int)Math.Round(placement.Y * shown), (int)Math.Round(rendered.Width * shown), (int)Math.Round(rendered.Height * shown));
        return new DrawingDocument
        {
            Picture = rendered,
            Drawings = Drawings,
            Shown = moved,
            NextStepNumber = NextStepNumber,
            Backdrop = new AddedBackdrop(Picture, look, placement),
            Original = Original,
        };
    }

    public void Dispose()
    {
        Picture.Dispose();
        Backdrop?.Picture.Dispose();
        foreach (var image in Drawings.OfType<ImageAnnotation>())
            image.Picture.Dispose();
    }

    private static string ReadIndex(ZipArchive archive)
    {
        using var reader = new StreamReader((archive.GetEntry(Index) ?? throw new InvalidDataException("The drawings are missing.")).Open());
        return reader.ReadToEnd();
    }

    private static (byte[], string)? ReadOriginal(ZipArchive archive, Stored stored)
    {
        if (stored.OriginalExtension is not { } extension || archive.GetEntry(OriginalName) is not { } entry)
            return null;
        using var content = entry.Open();
        using var memory = new MemoryStream();
        content.CopyTo(memory);
        return (memory.ToArray(), extension);
    }

    private static void AddPicture(ZipArchive archive, string name, Bitmap picture)
    {
        // Copying an annotated capture waits for this, and Windows' own PNG takes many times as long.
        using var entry = archive.CreateEntry(name, CompressionLevel.NoCompression).Open();
        // Some drawings come out smaller or larger on a picture with another number of pixels to the inch.
        PngCodec.Write(picture, entry, keepInches: true);
    }

    private static Bitmap ReadPicture(ZipArchiveEntry entry)
    {
        using var content = entry.Open();
        using var memory = new MemoryStream();
        content.CopyTo(memory);
        memory.Position = 0;
        using var loaded = new Bitmap(memory);
        return loaded.Clone(new Rectangle(Point.Empty, loaded.Size), PixelFormat.Format32bppArgb);
    }

    private static JsonSerializerOptions Options(List<Bitmap> written, List<Bitmap>? read) => new()
    {
        Converters = { new ColorConverter(), new PointConverter(), new RectangleConverter(), new PictureConverter(written, read) },
    };

    private sealed class ColorConverter : JsonConverter<Color>
    {
        public override Color Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) => Color.FromArgb(reader.GetInt32());
        public override void Write(Utf8JsonWriter writer, Color value, JsonSerializerOptions options) => writer.WriteNumberValue(value.ToArgb());
    }

    private sealed class PointConverter : JsonConverter<Point>
    {
        public override Point Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) =>
            JsonSerializer.Deserialize<int[]>(ref reader) is [var x, var y] ? new Point(x, y) : throw new JsonException();
        public override void Write(Utf8JsonWriter writer, Point value, JsonSerializerOptions options) => JsonSerializer.Serialize(writer, (int[])[value.X, value.Y]);
    }

    private sealed class RectangleConverter : JsonConverter<Rectangle>
    {
        public override Rectangle Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) =>
            JsonSerializer.Deserialize<int[]>(ref reader) is [var x, var y, var width, var height] ? new Rectangle(x, y, width, height) : throw new JsonException();
        public override void Write(Utf8JsonWriter writer, Rectangle value, JsonSerializerOptions options) => JsonSerializer.Serialize(writer, (int[])[value.X, value.Y, value.Width, value.Height]);
    }

    /// <summary>Pictures on top are their own files in the archive; the drawing only has the number.</summary>
    private sealed class PictureConverter(List<Bitmap> written, List<Bitmap>? read) : JsonConverter<Bitmap>
    {
        public override Bitmap Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options)
        {
            int index = reader.GetInt32();
            return read is not null && index >= 0 && index < read.Count ? read[index] : throw new JsonException();
        }

        public override void Write(Utf8JsonWriter writer, Bitmap value, JsonSerializerOptions options)
        {
            writer.WriteNumberValue(written.Count);
            written.Add(value);
        }
    }
}
