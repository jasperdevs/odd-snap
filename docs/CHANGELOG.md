### New
- **Drag recent captures into other apps.** Drag any capture out of the Recent captures window and drop it into a chat, an email or a folder.
- **A shortcut for Recent captures.** Choose one under Tools. Press it once to show the window and again to hide it. `OddSnap.exe recent` does the same.
- **A link to our Discord server** in Settings, under About.

### Fixed
- The search bar in History stays in place while you scroll.
- **Recordings play smoothly in the editor.** It shows the video itself now, up to 60 pictures a second. Before, it only flipped through a few small ones.
- The editor no longer shows black bars around a recording.
- **Dragging to the edge of the screen takes all of it.** One row and one column of pixels were missing before, which left a black line in recordings.
- **MP4 and MKV recordings of games are much smaller.** A test clip at 1440p and 60 pictures a second went from 94 to 37 Mbit/s and looked nearly the same.
- **The shortcut for Freeform select works.** You could choose one before, but it did nothing.
- Sound that starts a moment after the picture stays in time with it.
- A recording tells you when the camera could not start. If its sound can't be added, the sound files stay next to the video.
- The Recent captures window lists everything right away. Before, one slow file held up the ones after it.
- Deleting a screenshot in History no longer jumps back to the top or clears your search.
- Installing an offline translator switches to it only once it is installed.
- **Uninstalling from Settings removes the program too.** Before, only your settings went.
- Going back to the automatic language works right away. Before, the old language stayed until a restart.
- With OddSnap in Thai, file names have the usual year, and uploads to S3 work.
- Uploads work for file names with characters like # and %.
- **Linux and Mac:** Stickers have the right colors.
- **Linux:** Holding a shortcut on X11 no longer sets it off again and again.
- **Linux:** On GNOME, OddSnap can ask for permission to take screenshots from any app. Before, new versions of GNOME refused the first one without asking.
- **Linux:** On Wayland, a recording across two monitors shows both. Before, one half was black.
