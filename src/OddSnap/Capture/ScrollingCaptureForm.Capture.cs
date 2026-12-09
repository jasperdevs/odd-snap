using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class ScrollingCaptureForm
{
    /// <summary>Pixels the page moves per step while Down is held, about 60 steps a second: a steady reading pace.</summary>
    private const int HoldScrollStep = 14;

    private ScrollStitcher? _stitcher; // only used by the picture being added, see _adding
    private Task _adding = Task.CompletedTask;
    private int _frameCount;
    private bool _lostTrack;
    private Thread? _holdScroll;

    /// <summary>
    /// Takes a picture of the area and adds it next to the screen, so the bar and scrolling stay smooth.
    /// While the last one is still being added, a timer's picture is skipped: the next one has it all.
    /// </summary>
    private void CaptureFrame(bool waitForLast)
    {
        if (_state != State.Capturing || _captureCts.IsCancellationRequested)
            return;
        if (!_adding.IsCompleted)
        {
            if (!waitForLast)
                return;
            _adding.Wait();
        }

        Bitmap frame;
        try
        {
            frame = ScreenCapture.CaptureRegion(_screenRegion, _showCursor);
        }
        catch (Exception ex)
        {
            // Capture can fail now and then; skip this one. Never a picture at all is reported.
            if (_frameCount == 0 && ++_initialCaptureFailures >= 3)
                Fail(string.IsNullOrWhiteSpace(ex.Message) ? "Unable to capture this region." : ex.Message);
            else if (_frameCount == 0)
                _initialCaptureFailureMessage ??= ex.Message;
            return;
        }

        if (_stitcher is null)
        {
            _stitcher = new ScrollStitcher(frame);
            _frameCount = 1;
            _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
            return;
        }

        var stitcher = _stitcher;
        _adding = Task.Run(() => stitcher.Add(frame)).ContinueWith(task =>
        {
            if (task.IsFaulted)
                AppDiagnostics.LogWarning("scrolling-capture.add", task.Exception!.GetBaseException().Message, task.Exception);
            else if (!IsDisposed && IsHandleCreated)
                BeginInvoke(() => Added(task.Result, stitcher.Added + 1));
        }, TaskScheduler.Default);
    }

    private void Added(ScrollStitcher.Result result, int frames)
    {
        if (_state != State.Capturing)
            return;

        _frameCount = frames;
        switch (result)
        {
            case ScrollStitcher.Result.Added:
                _lostTrack = false;
                _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
                break;
            case ScrollStitcher.Result.NoMatch when !_lostTrack:
                // Scrolled further than a screen since the last picture that fit, or only past empty space.
                _lostTrack = true;
                _controlBar?.SetStatus(LocalizationService.Translate("Lost track. Scroll back up a little"));
                break;
            case ScrollStitcher.Result.Full:
                StopHoldScrolling();
                _controlBar?.SetStatus(LocalizationService.Translate("Reached the longest picture OddSnap can make"));
                StopAutomaticTimer();
                // Long enough to read, then it finishes as if Finish was pressed.
                var finish = new System.Windows.Forms.Timer { Interval = 1500 };
                finish.Tick += (_, _) =>
                {
                    finish.Dispose();
                    StopCapturing();
                };
                finish.Start();
                break;
        }
    }

    /// <summary>
    /// Scrolls the page down at a steady pace for as long as Down is held, like a mouse wheel turned slowly.
    /// The page has to be under the pointer, so it is moved there if it is somewhere else.
    /// </summary>
    private void StartHoldScrolling()
    {
        if (_holdScroll is { IsAlive: true })
            return;

        var cursor = Cursor.Position;
        if (!_screenRegion.Contains(cursor))
            Cursor.Position = new Point(_screenRegion.Left + _screenRegion.Width / 2, _screenRegion.Top + _screenRegion.Height / 2);

        var token = _captureCts.Token;
        _holdScroll = new Thread(() =>
        {
            _ = Native.Winmm.timeBeginPeriod(1);
            try
            {
                while (!token.IsCancellationRequested && Native.User32.GetAsyncKeyState((int)Keys.Down) < 0)
                {
                    Native.User32.ScrollWheel(-HoldScrollStep);
                    Thread.Sleep(16);
                }
            }
            finally
            {
                _ = Native.Winmm.timeEndPeriod(1);
            }
        })
        { IsBackground = true, Name = "ScrollingCaptureHold" };
        _holdScroll.Start();
    }

    private void StopHoldScrolling() => _holdScroll?.Join(100);

    private void FinishCapture()
    {
        CloseCaptureBorder();
        _controlBar?.Close();
        _controlBar?.Dispose();
        _controlBar = null;
        StopHoldScrolling();

        if (_stitcher is null)
        {
            Fail(_initialCaptureFailureMessage ?? "No frames captured.");
            return;
        }

        _adding.Wait();
        var page = _stitcher.Finish();
        ReleaseCaptureBitmaps();
        CaptureCompleted?.Invoke(page);
        _state = State.Done;
        Close();
    }

    private void ReleaseCaptureBitmaps()
    {
        try { _adding.Wait(); } catch (AggregateException) { }
        _stitcher?.Dispose();
        _stitcher = null;
        _frameCount = 0;
    }
}
