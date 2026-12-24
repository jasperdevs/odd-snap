namespace System.Drawing;

/// <summary>An .ico file: the same picture in several sizes.</summary>
public sealed class Icon : IDisposable
{
    private readonly byte[] _file;

    public Icon(IO.Stream stream)
    {
        using var copy = new IO.MemoryStream();
        stream.CopyTo(copy);
        _file = copy.ToArray();
    }

    public Icon(string path) => _file = IO.File.ReadAllBytes(path);

    /// <summary>The largest one.</summary>
    public Bitmap ToBitmap() => new(new IO.MemoryStream(_file));

    internal Avalonia.Controls.WindowIcon ToAvalonia()
    {
        using var picture = ToBitmap();
        using var png = new IO.MemoryStream();
        picture.Save(png, Imaging.ImageFormat.Png);
        png.Position = 0;
        return new Avalonia.Controls.WindowIcon(png);
    }

    public void Dispose() { }
}
