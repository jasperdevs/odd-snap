namespace OddSnap.Models;

public enum WebcamPosition
{
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

public enum WebcamSize
{
    Small,
    Medium,
    Large,
}

/// <summary>Camera overlay drawn into video recordings (facecam).</summary>
public sealed record WebcamOptions(string? DeviceId, WebcamPosition Position, WebcamSize Size, bool Mirror = true)
{
    /// <summary>Height of the camera box as a share of the video height.</summary>
    public double HeightFraction => Size switch
    {
        WebcamSize.Small => 0.20,
        WebcamSize.Large => 0.36,
        _ => 0.28,
    };
}
