const e={html:`<p>ShareX is only released for Windows. For Mac and Linux there are public test builds, as of December 2026, and the makers say they &quot;are for testing and are not releases.&quot;</p>
<p>If you want a finished app with many of the same tools, OddSnap runs on Mac, Linux, and Windows. It&#39;s our own app, so take our word for it with that in mind. It is free and open source, like ShareX.</p>
<h2 id="what-you-get-with-oddsnap">What you get with OddSnap</h2>
<p>A lot of what people use ShareX for is here: capture an area, a window, or something that scrolls, copy text from the screen, record video or GIFs, pick a color, measure in pixels, read a QR code, and upload to 21 places.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/settings-still.webp" /><img src="/assets/site/settings.webp" alt="OddSnap's settings on a Mac" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Download OddSnap</a> for your system. You need macOS 13 or newer, or almost any Linux distribution.</li>
<li>On a Mac, drag it into Applications. On Linux, allow the AppImage to run as a program and open it.</li>
<li>Press <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac, or <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on Linux, and pick a tool.</li>
<li>Give your favorite tools their own shortcuts in settings, under <strong>Tools</strong>.</li>
</ol>
<p>Two things it does differently from ShareX:</p>
<ul>
<li><strong>Drawings stay editable.</strong> Open a saved screenshot again and you can still move, recolor, or remove what you drew.</li>
<li><strong>It hides the words you choose.</strong> Type a name once, and it&#39;s blacked out in every screenshot before it&#39;s saved. It can miss small or fancy text and doesn&#39;t cover recordings, so look before you send.</li>
</ul>
<p>Good to know before you start: ShareX on Windows has more tools and settings than OddSnap. OddSnap&#39;s Mac and Linux versions are much newer than its Windows version. On Linux, copying text needs Tesseract, and recording on Wayland needs GStreamer. Both are in your software manager.</p>
<h2 id="how-to-try-the-sharex-test-builds">How to try the ShareX test builds</h2>
<ol>
<li>Sign in to GitHub. A free account is enough, but GitHub gives these files only to people who are signed in.</li>
<li>Open the <a href="https://getsharex.com/artifacts/" target="_blank" rel="noopener noreferrer">ShareX page for Mac and Linux builds</a>.</li>
<li>Pick the right file. M1 Macs and newer need arm64, Intel Macs need x64. On Linux, type <code>uname -m</code> in a terminal: x86_64 means x64, and aarch64 means ARM64.</li>
<li>Unzip it. Inside is a .dmg for Mac, or a .deb, .rpm, AppImage, or .tar.gz for Linux.</li>
</ol>
<p>Each build is kept for 90 days. If an old link stops working, go back to the page for a newer one.</p>
<p>Testers share their results in <a href="https://github.com/ShareX/ShareX/issues/8867" target="_blank" rel="noopener noreferrer">one long thread on GitHub</a>. On Linux with Xfce, people report that screenshots, shortcuts, and recording work. On KDE with Wayland and several monitors, some saw the selection in the wrong place. A Mac tester reported wrong colors and a crash, and the makers say newer builds fix both. This changes from week to week, so read the newest messages first.</p>
<h2 id="how-they-compare">How they compare</h2>
<div class="wide"><table>
<thead>
<tr>
<th>App</th>
<th>Runs on</th>
<th>Price</th>
<th>Scrolling</th>
<th>Copies text</th>
<th>Records</th>
</tr>
</thead>
<tbody><tr>
<td>ShareX</td>
<td>Windows, test builds for Mac and Linux</td>
<td>Free</td>
<td>Yes, on Windows</td>
<td>Yes, on Windows</td>
<td>Yes, on Windows</td>
</tr>
<tr>
<td>OddSnap</td>
<td>Windows, Mac, Linux</td>
<td>Free</td>
<td>Yes</td>
<td>Yes</td>
<td>Yes</td>
</tr>
<tr>
<td>CleanShot X</td>
<td>Mac</td>
<td>$35 once</td>
<td>Yes</td>
<td>Yes</td>
<td>Yes</td>
</tr>
<tr>
<td>Shottr</td>
<td>Mac</td>
<td>Free, $12 for work</td>
<td>Yes</td>
<td>Yes</td>
<td>Not mentioned</td>
</tr>
<tr>
<td>Spectacle</td>
<td>Linux</td>
<td>Free</td>
<td>No</td>
<td>Yes, since Plasma 6.6</td>
<td>Yes</td>
</tr>
<tr>
<td>Flameshot</td>
<td>Windows, Mac, Linux</td>
<td>Free</td>
<td>No</td>
<td>No</td>
<td>No</td>
</tr>
</tbody></table></div>
<p>Prices are from December 2026. &quot;Not mentioned&quot; means the app&#39;s site doesn&#39;t talk about it. The test builds are still changing, so the table shows what ShareX does on Windows.</p>
<h2 id="other-ways">Other ways</h2>
<ul>
<li><strong>CleanShot X</strong> is a paid Mac app. Its video editor goes further than OddSnap&#39;s, with zooms that follow the cursor. See <a href="/blog/cleanshot-alternatives/">CleanShot alternatives</a>.</li>
<li><strong>Shottr</strong> is a very small Mac app for screenshots.</li>
<li><strong>Spectacle</strong> comes from KDE, so if you use Plasma you may have it already.</li>
<li><strong>Flameshot</strong> is good for drawing on a capture right away.</li>
</ul>
<h2 id="who-should-wait-for-sharex">Who should wait for ShareX</h2>
<p>Wait, or help test, if you depend on your own custom uploaders or on steps that run by themselves after each capture. ShareX is stronger there, and setting that up again somewhere else takes time.</p>
<p>On Windows, this is no reason to leave. ShareX was rewritten there in October 2026 and gets updates often.</p>
<h2 id="questions">Questions</h2>
<h3 id="when-will-sharex-for-mac-and-linux-be-released">When will ShareX for Mac and Linux be released?</h3>
<p>We found no date. The work is planned for version 23, and the task was still open in December 2026.</p>
<h3 id="can-i-install-sharex-with-flatpak">Can I install ShareX with Flatpak?</h3>
<p>Not from the page with the test builds. The makers do list Flatpak as a goal.</p>
<h3 id="why-does-wayland-cause-trouble-for-screenshot-apps">Why does Wayland cause trouble for screenshot apps?</h3>
<p>On Wayland, an app has to ask your desktop for a picture of the screen, and each desktop answers a little differently. Here is <a href="/blog/screenshots-on-wayland/">what works on Wayland</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://getsharex.com/artifacts/" target="_blank" rel="noopener noreferrer">macOS and Linux builds, ShareX</a></li>
<li><a href="https://github.com/ShareX/ShareX/issues/8867" target="_blank" rel="noopener noreferrer">ShareX on Windows, macOS, and Linux, GitHub</a></li>
<li><a href="https://getsharex.com/changelog" target="_blank" rel="noopener noreferrer">Changelog, ShareX</a></li>
<li>CleanShot: <a href="https://cleanshot.com/pricing" target="_blank" rel="noopener noreferrer">pricing</a> and <a href="https://cleanshot.com/features" target="_blank" rel="noopener noreferrer">features</a></li>
<li><a href="https://shottr.cc/" target="_blank" rel="noopener noreferrer">Shottr</a> and <a href="https://shottr.cc/purchase.html" target="_blank" rel="noopener noreferrer">its prices</a></li>
<li>Spectacle: <a href="https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/" target="_blank" rel="noopener noreferrer">text recognition</a> and <a href="https://bugs.kde.org/show_bug.cgi?id=450719" target="_blank" rel="noopener noreferrer">the request for scrolling</a></li>
<li>Flameshot requests: <a href="https://github.com/flameshot-org/flameshot/issues/1130" target="_blank" rel="noopener noreferrer">scrolling</a>, <a href="https://github.com/flameshot-org/flameshot/issues/702" target="_blank" rel="noopener noreferrer">text</a>, and <a href="https://github.com/flameshot-org/flameshot/issues/3688" target="_blank" rel="noopener noreferrer">recording</a></li>
</ul>
</footer>`};export{e as default};
