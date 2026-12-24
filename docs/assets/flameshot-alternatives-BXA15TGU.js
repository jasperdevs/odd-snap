const e={html:`<p>Flameshot has no scrolling capture and can&#39;t copy text from the screen, as of version 15 from November 2026. OddSnap does both, on the same three systems: Windows, Mac, and Linux.</p>
<p>OddSnap is our own app, so take our word for it with that in mind. It&#39;s free and open source, like Flameshot. ShareX, Shottr, and Spectacle are other options, and there&#39;s a way to add text copying to Flameshot itself on Linux.</p>
<h2 id="oddsnap-scroll-copy-text-and-still-draw-first">OddSnap: scroll, copy text, and still draw first</h2>
<p>You select an area and can draw on it before you save, much like in Flameshot. <a href="/downloads/">Install OddSnap</a>, then try the two things you were missing.</p>
<p><strong>A long page or chat</strong></p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac.</li>
<li>Choose <strong>Scroll capture</strong> and drag over the part that scrolls.</li>
<li>Scroll down slowly, then press <strong>Finish</strong>.</li>
</ol>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/scrolling-still.webp" /><img src="/assets/site/scrolling.webp" alt="A long article being captured while it scrolls, next to the finished picture" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p><strong>Text you can&#39;t select</strong></p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span> on a Mac.</li>
<li>Drag over the words and paste them where you need them.</li>
</ol>
<p>On Linux this uses Tesseract, so install that first with your software manager. More in <a href="/blog/copy-text-from-picture/">how to copy text from a picture</a>.</p>
<p>You also get screen recording, and drawings you can still move or remove after saving. Recording on Wayland needs GStreamer.</p>
<h2 id="will-flameshot-get-these-features">Will Flameshot get these features?</h2>
<ul>
<li><strong>Scrolling:</strong> maybe. The request is still open. In November 2026 one of its makers wrote that it&#39;s &quot;on the table,&quot; and that they would welcome the code from someone. It would be a big change.</li>
<li><strong>Copying text:</strong> not in the app itself. One of the makers says it belongs in a plug-in, and the plug-in system isn&#39;t finished.</li>
<li><strong>Recording:</strong> no. They closed that request because it&#39;s outside what Flameshot is for.</li>
</ul>
<p>That&#39;s a choice, not neglect. Flameshot stays focused on purpose and gets regular updates.</p>
<h2 id="keep-flameshot-and-copy-text-anyway">Keep Flameshot and copy text anyway</h2>
<p>On Linux with X11, you can hand the capture to Tesseract. Someone shared this command in the request on GitHub:</p>
<p><code>flameshot gui --raw | tesseract stdin stdout | xclip -in -selection clipboard</code></p>
<ol>
<li>Install <code>tesseract-ocr</code> (or <code>tesseract</code>) and <code>xclip</code> with your software manager.</li>
<li>Run the command in a terminal, select an area, and confirm it.</li>
<li>Paste. If it works, give the command a shortcut in the keyboard settings of your desktop.</li>
</ol>
<p>We haven&#39;t checked it on every desktop. <code>xclip</code> is made for X11, so Wayland needs another clipboard tool.</p>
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
<td>Flameshot</td>
<td>Windows, Mac, Linux</td>
<td>Free</td>
<td>No</td>
<td>No</td>
<td>No</td>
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
<td>ShareX</td>
<td>Windows</td>
<td>Free</td>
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
<td>CleanShot X</td>
<td>Mac</td>
<td>$35 once</td>
<td>Yes</td>
<td>Yes</td>
<td>Yes</td>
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
<td>Snipping Tool</td>
<td>Windows</td>
<td>Comes with Windows</td>
<td>No</td>
<td>Yes</td>
<td>Yes</td>
</tr>
</tbody></table></div>
<p>Prices are from December 2026. &quot;Not mentioned&quot; means the app&#39;s site doesn&#39;t talk about it.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>ShareX</strong> scrolls by itself and has many more tools than Flameshot or OddSnap, with more settings to match.</p>
<p><strong>Shottr</strong> is a light Mac app for screenshots. <strong>CleanShot X</strong> adds recording with a strong video editor.</p>
<p><strong>Spectacle</strong> is a good fit on KDE Plasma if you don&#39;t need scrolling. KDE closed that request, because it can&#39;t be done without help from each app.</p>
<h2 id="who-should-stay-with-flameshot">Who should stay with Flameshot</h2>
<p>Stay if you select, draw an arrow, and paste, and that&#39;s your whole day. Flameshot is made for that, many Linux systems have it in their software manager, and you can control it from the command line and through D-Bus.</p>
<h2 id="questions">Questions</h2>
<h3 id="why-does-flameshot-ask-which-monitor-to-capture">Why does Flameshot ask which monitor to capture?</h3>
<p>That is new since version 14, from June 2026. Before, on Windows and Linux, it covered all monitors at once. Since version 15 you can choose with the keyboard.</p>
<h3 id="does-flameshot-work-on-wayland">Does Flameshot work on Wayland?</h3>
<p>Yes, but its page calls support on GNOME and Plasma experimental. If your captures are black or fail, see <a href="/blog/screenshots-on-wayland/">what works on Wayland</a>.</p>
<h3 id="can-flameshot-blur-text">Can Flameshot blur text?</h3>
<p>Yes, it can blur and pixelate. For passwords, draw a solid box instead. <a href="/blog/is-blur-enough-to-hide-text/">Blur isn&#39;t always enough</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li>Flameshot on GitHub: <a href="https://github.com/flameshot-org/flameshot" target="_blank" rel="noopener noreferrer">about the app</a>, <a href="https://github.com/flameshot-org/flameshot/releases" target="_blank" rel="noopener noreferrer">releases</a>, and the requests for <a href="https://github.com/flameshot-org/flameshot/issues/1130" target="_blank" rel="noopener noreferrer">scrolling</a>, <a href="https://github.com/flameshot-org/flameshot/issues/702" target="_blank" rel="noopener noreferrer">text</a>, and <a href="https://github.com/flameshot-org/flameshot/issues/3688" target="_blank" rel="noopener noreferrer">recording</a></li>
<li><a href="https://getsharex.com/docs/scrolling-screenshot" target="_blank" rel="noopener noreferrer">Scrolling screenshot, ShareX</a></li>
<li><a href="https://shottr.cc/" target="_blank" rel="noopener noreferrer">Shottr</a> and <a href="https://cleanshot.com/features" target="_blank" rel="noopener noreferrer">CleanShot&#39;s features</a></li>
<li>Spectacle: <a href="https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/" target="_blank" rel="noopener noreferrer">text recognition</a> and <a href="https://bugs.kde.org/show_bug.cgi?id=450719" target="_blank" rel="noopener noreferrer">the request for scrolling</a></li>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Snipping Tool, Microsoft</a></li>
</ul>
</footer>`};export{e as default};
