using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class ScrollingCaptureForm
{
    /// <summary>Pixels the page moves per step while an arrow key is held, about 60 steps a second: a steady reading pace.</summary>
    private const int HoldScrollStep = 14;

    private ScrollStitcher? _stitcher; // only used by the picture being added, see _adding
    private Task _adding = Task.CompletedTask;
    private int _frameCount;
    private bool _lostTrack;
    private Thread? _holdScroll;
    private Keys _holdKey;
    private long _stillSince;
    private volatile bool _holdDone;

    /// <summary>How long the page has to stand still while Down or Right is held before that counts as its end. Long enough for more of it to load.</summary>
    private static readonly TimeSpan EndOfPageWait = TimeSpan.FromSeconds(1.2);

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
        // While the page moves, pictures follow each other faster: a quick turn of the wheel stays within one view.
        if (_captureTimer is not null)
            _captureTimer.Interval = result == ScrollStitcher.Result.NoChange ? CaptureIntervalMs : MovingIntervalMs;
        if (_lostTrack && result is ScrollStitcher.Result.Added or ScrollStitcher.Result.Known or ScrollStitcher.Result.NoChange)
        {
            _lostTrack = false;
            _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
        }

        if (result != ScrollStitcher.Result.NoChange || _holdScroll is not { IsAlive: true })
            _stillSince = 0;
        switch (result)
        {
            case ScrollStitcher.Result.NoChange when frames > 1 && _holdKey is (Keys.Down or Keys.Right) && _holdScroll is { IsAlive: true }:
                // OddSnap is scrolling and the page no longer moves: that was the end of it. At its start there may be more
                // to come the other way.
                if (_stillSince == 0)
                    _stillSince = System.Diagnostics.Stopwatch.GetTimestamp();
                else if (System.Diagnostics.Stopwatch.GetElapsedTime(_stillSince) >= EndOfPageWait)
                    StopCapturing();
                break;
            case ScrollStitcher.Result.Added:
                _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
                break;
            case ScrollStitcher.Result.NoMatch when !_lostTrack:
                // Scrolled further than a screen since the last picture that fit, or only past empty space. Nothing is
                // added until a part comes back that is on the page already.
                _lostTrack = true;
                _controlBar?.SetStatus(LocalizationService.Translate("Lost track. Scroll back a little"));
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
    /// Scrolls the page at a steady pace for as long as an arrow key is held, like a mouse wheel turned slowly.
    /// The page has to be under the pointer, so it is moved there if it is somewhere else.
    /// </summary>
    private void StartHoldScrolling(Keys key)
    {
        if (_holdScroll is { IsAlive: true } || !Native.User32.CanScrollWheel)
            return;

        var cursor = Cursor.Position;
        if (!_screenRegion.Contains(cursor))
            Cursor.Position = new Point(_screenRegion.Left + _screenRegion.Width / 2, _screenRegion.Top + _screenRegion.Height / 2);

        _holdKey = key;
        int step = key is Keys.Down or Keys.Right ? -HoldScrollStep : HoldScrollStep;
        bool sideways = key is Keys.Left or Keys.Right;
        var token = _captureCts.Token;
        _holdScroll = new Thread(() =>
        {
            _ = Native.Winmm.timeBeginPeriod(1);
            try
            {
                while (!_holdDone && !token.IsCancellationRequested && Native.User32.GetAsyncKeyState((int)key) < 0)
                {
                    Native.User32.ScrollWheel(step, sideways);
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

    /// <summary>Also with the key still held: the capture is over.</summary>
    private void StopHoldScrolling()
    {
        _holdDone = true;
        _holdScroll?.Join(100);
    }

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
