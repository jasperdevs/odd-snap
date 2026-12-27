using System.Windows.Threading;
using OddSnap.Models;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    /// <summary>Makes the notification while the area is chosen. Call it on the thread of the overlay.</summary>
    partial void PrepareToastBehindOverlay(CaptureMode mode, bool opensEditor)
    {
        bool forPicture = mode is not (CaptureMode.Ocr or CaptureMode.ColorPicker or CaptureMode.Scan);
        if (opensEditor || forPicture && !WantsPreview(NormalizeAfterCaptureAction(_settingsService!.Settings.AfterCapture)))
            return;

        // Once the overlay has nothing left to do, so that its toolbar does not have to share the processor.
        EventHandler? idle = null;
        idle = (_, _) =>
        {
            System.Windows.Forms.Application.Idle -= idle;
            _ = TryPostToAppDispatcher(() =>
            {
                if (Volatile.Read(ref _isShuttingDown) != 0 || Volatile.Read(ref _isCapturing) == 0)
                    return;

                ToastWindow.PrepareNext(forPicture);
                ScheduleIdleMemoryTrim(); // which lets go of it, also when the capture is cancelled
            }, DispatcherPriority.ApplicationIdle, "capture.prepare-toast-post");
        };
        System.Windows.Forms.Application.Idle += idle;
    }
}
