const e={html:`<p>Press <span class="press"><kbd>Print</kbd></span>. On GNOME and on KDE Plasma it opens the screenshot tool, where you pick an area, a window, or the whole screen.</p>
<p>What happens after that is different. GNOME saves the picture by itself, while KDE Plasma waits for you to press save. If you don&#39;t know which one you have, look in the system settings under <strong>About</strong>.</p>
<h2 id="gnome">GNOME</h2>
<p>Ubuntu and Fedora Workstation use GNOME unless you picked something else.</p>
<div class="wide"><table>
<thead>
<tr>
<th>What you want</th>
<th>Press</th>
</tr>
</thead>
<tbody><tr>
<td>Choose first</td>
<td><span class="press"><kbd>Print</kbd></span></td>
</tr>
<tr>
<td>The window you&#39;re in</td>
<td><span class="press"><kbd>Alt</kbd>+<kbd>Print</kbd></span></td>
</tr>
<tr>
<td>The whole screen</td>
<td><span class="press"><kbd>Shift</kbd>+<kbd>Print</kbd></span></td>
</tr>
</tbody></table></div>
<p>After <span class="press"><kbd>Print</kbd></span>, you can stay on the keyboard: <span class="press"><kbd>S</kbd></span> for an area, <span class="press"><kbd>C</kbd></span> for the screen, <span class="press"><kbd>W</kbd></span> for a window, <span class="press"><kbd>P</kbd></span> to show the mouse pointer, and <span class="press"><kbd>Enter</kbd></span> to take it.</p>
<p>Every picture is copied and also saved in Pictures, Screenshots.</p>
<h2 id="kde-plasma">KDE Plasma</h2>
<p>KDE&#39;s tool is called Spectacle.</p>
<div class="wide"><table>
<thead>
<tr>
<th>What you want</th>
<th>Press</th>
</tr>
</thead>
<tbody><tr>
<td>Open Spectacle</td>
<td><span class="press"><kbd>Print</kbd></span> or <span class="press"><kbd>Meta</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span></td>
</tr>
<tr>
<td>An area</td>
<td><span class="press"><kbd>Meta</kbd>+<kbd>Shift</kbd>+<kbd>Print</kbd></span></td>
</tr>
<tr>
<td>The window you&#39;re in</td>
<td><span class="press"><kbd>Meta</kbd>+<kbd>Print</kbd></span></td>
</tr>
<tr>
<td>The window under the pointer</td>
<td><span class="press"><kbd>Meta</kbd>+<kbd>Ctrl</kbd>+<kbd>Print</kbd></span></td>
</tr>
<tr>
<td>The whole desktop</td>
<td><span class="press"><kbd>Shift</kbd>+<kbd>Print</kbd></span></td>
</tr>
</tbody></table></div>
<p><span class="press"><kbd>Meta</kbd></span> is the key with the Windows logo on most keyboards.</p>
<p>The keys for an area, a window, or the desktop save the picture directly. After <span class="press"><kbd>Print</kbd></span>, Spectacle shows it in a window instead, and nothing is saved until you press <strong>Save As</strong>. To change that, click <strong>Configure...</strong> and turn on <strong>Save file to default folder</strong>. That page also has <strong>Copy image to clipboard</strong>, which is handy if you mostly paste into chats.</p>
<h2 id="the-same-on-every-desktop-oddsnap">The same on every desktop: OddSnap</h2>
<p>If you switch between desktops, or use Windows or a Mac at work, it helps when the keys stay the same. OddSnap runs on most distributions, with GNOME, KDE Plasma, and others, on Wayland and X11. It&#39;s free, open source under GPL-3.0, and has no account.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/full-screen-still.webp" /><img src="/assets/site/full-screen.webp" alt="Capturing the whole screen with one shortcut" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Download the AppImage</a>.</li>
<li>Right-click the file, open its properties, and allow it to run as a program. Then open it.</li>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> and drag over what you want. On Wayland, your desktop may ask you to allow the shortcuts first.</li>
</ol>
<p>It copies the picture, saves it in Pictures/OddSnap, and shows a preview. The toolbar also has scrolling capture, copying text, a color picker, and screen recording. You can still change your drawings after you saved the picture.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/ocr-still.webp" /><img src="/assets/site/ocr.webp" alt="Copying text from the screen" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>Copying text needs Tesseract. It&#39;s in your software manager as <code>tesseract</code> or <code>tesseract-ocr</code>.</p>
<p>Want it on the <span class="press"><kbd>Print</kbd></span> key? Give OddSnap that key in its settings under <strong>Tools</strong>, and take it away from your desktop&#39;s own tool in the keyboard settings first.</p>
<h2 id="when-it-goes-wrong">When it goes wrong</h2>
<ul>
<li><strong>The picture is black, or an app says it can&#39;t capture.</strong> Older apps read the screen directly, and Wayland doesn&#39;t allow that. Here is <a href="/blog/screenshots-on-wayland/">what works on Wayland</a>.</li>
<li><strong><span class="press"><kbd>Print</kbd></span> does nothing on a laptop.</strong> Try it together with <span class="press"><kbd>Fn</kbd></span>.</li>
<li><strong>You took it but there&#39;s no file.</strong> On KDE, that is normal after <span class="press"><kbd>Print</kbd></span>, until you turn saving on. See <a href="/blog/where-are-my-screenshots-saved/">where screenshots are saved</a>.</li>
</ul>
<h2 id="questions">Questions</h2>
<h3 id="how-do-i-take-a-screenshot-after-a-few-seconds">How do I take a screenshot after a few seconds?</h3>
<p>In Spectacle, set <strong>Delay</strong> before you take a new one. In OddSnap, choose 3, 5, or 10 seconds in the settings under <strong>Capture</strong>. It&#39;s useful for <a href="/blog/screenshot-a-menu-or-tooltip/">menus that close</a>.</p>
<h3 id="can-i-record-the-screen-too">Can I record the screen too?</h3>
<p>Yes. On GNOME, press <span class="press"><kbd>Print</kbd></span> and then <span class="press"><kbd>V</kbd></span> to switch to video. On KDE Plasma, <span class="press"><kbd>Meta</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span> records an area. In OddSnap, it&#39;s <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span>.</p>
<h3 id="can-i-use-flameshot-instead">Can I use Flameshot instead?</h3>
<p>Yes. Flameshot is free, gets regular updates, and lets you draw on a picture. It has no scrolling or text copying yet. We <a href="/blog/flameshot-alternatives/">compared the alternatives</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html" target="_blank" rel="noopener noreferrer">Screenshots and screencasts, GNOME</a></li>
<li><a href="https://github.com/KDE/spectacle/blob/master/desktop/org.kde.spectacle.desktop.cmake" target="_blank" rel="noopener noreferrer">Spectacle&#39;s default shortcuts, KDE</a></li>
<li><a href="https://github.com/KDE/spectacle/blob/master/doc/index.docbook" target="_blank" rel="noopener noreferrer">The Spectacle Handbook, KDE</a></li>
<li><a href="https://github.com/KDE/spectacle/blob/master/src/Gui/SettingsDialog/spectacle.kcfg" target="_blank" rel="noopener noreferrer">Spectacle&#39;s default settings, KDE</a></li>
<li><a href="https://github.com/flameshot-org/flameshot/issues/1130" target="_blank" rel="noopener noreferrer">Scrolling request</a> and <a href="https://github.com/flameshot-org/flameshot/issues/702" target="_blank" rel="noopener noreferrer">text request</a>, Flameshot</li>
</ul>
</footer>`};export{e as default};
