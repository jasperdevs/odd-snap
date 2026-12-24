namespace System.Drawing
{
    [Flags]
    public enum FontStyle { Regular = 0, Bold = 1, Italic = 2, Underline = 4, Strikeout = 8 }
    public enum GraphicsUnit { World, Display, Pixel, Point, Inch, Document, Millimeter }
    public enum StringAlignment { Near, Center, Far }
    public enum StringTrimming { None, Character, Word, EllipsisCharacter, EllipsisWord, EllipsisPath }

    [Flags]
    public enum StringFormatFlags
    {
        DirectionRightToLeft = 1, DirectionVertical = 2, FitBlackBox = 4, DisplayFormatControl = 32,
        NoFontFallback = 1024, MeasureTrailingSpaces = 2048, NoWrap = 4096, LineLimit = 8192, NoClip = 16384
    }

    public enum RotateFlipType
    {
        RotateNoneFlipNone = 0, Rotate180FlipXY = 0, Rotate90FlipNone = 1, Rotate270FlipXY = 1,
        Rotate180FlipNone = 2, RotateNoneFlipXY = 2, Rotate270FlipNone = 3, Rotate90FlipXY = 3,
        RotateNoneFlipX = 4, Rotate180FlipY = 4, Rotate90FlipX = 5, Rotate270FlipY = 5,
        Rotate180FlipX = 6, RotateNoneFlipY = 6, Rotate270FlipX = 7, Rotate90FlipY = 7
    }
}

namespace System.Drawing.Drawing2D
{
    public enum SmoothingMode { Invalid = -1, Default, HighSpeed, HighQuality, None, AntiAlias }
    public enum PixelOffsetMode { Invalid = -1, Default, HighSpeed, HighQuality, None, Half }
    public enum CompositingMode { SourceOver, SourceCopy }
    public enum CompositingQuality { Invalid = -1, Default, HighSpeed, HighQuality, GammaCorrected, AssumeLinear }
    public enum InterpolationMode { Invalid = -1, Default, Low, High, Bilinear, Bicubic, NearestNeighbor, HighQualityBilinear, HighQualityBicubic }
    public enum LineCap { Flat = 0, Square = 1, Round = 2, Triangle = 3 }
    public enum LineJoin { Miter, Bevel, Round, MiterClipped }
    public enum DashStyle { Solid, Dash, Dot, DashDot, DashDotDot, Custom }
    public enum DashCap { Flat = 0, Round = 2, Triangle = 3 }
    public enum PenAlignment { Center, Inset, Outset, Left, Right }
    public enum FillMode { Alternate, Winding }
    public enum WrapMode { Tile, TileFlipX, TileFlipY, TileFlipXY, Clamp }
    public enum LinearGradientMode { Horizontal, Vertical, ForwardDiagonal, BackwardDiagonal }
    public enum CombineMode { Replace, Intersect, Union, Xor, Exclude, Complement }
    public enum MatrixOrder { Prepend, Append }
}

namespace System.Drawing.Text
{
    public enum TextRenderingHint { SystemDefault, SingleBitPerPixelGridFit, SingleBitPerPixel, AntiAliasGridFit, AntiAlias, ClearTypeGridFit }
}

namespace System.Drawing.Imaging
{
    public enum PixelFormat
    {
        Undefined = 0, Format24bppRgb = 137224, Format32bppRgb = 139273, Format32bppPArgb = 925707, Format32bppArgb = 2498570
    }

    public enum ImageLockMode { ReadOnly = 1, WriteOnly = 2, ReadWrite = 3, UserInputBuffer = 4 }
    public enum ColorMatrixFlag { Default, SkipGrays, AltGrays }
    public enum ColorAdjustType { Default, Bitmap, Brush, Pen, Text, Count, Any }
}
