const e={html:`<p>Greenshot is a Windows app first. Its Mac version costs $1.99 and was last updated in June 2020, and its download page has nothing for Linux.</p>
<p>OddSnap runs on both, and like Greenshot it&#39;s free, open source, and lets you change your drawings later. It&#39;s our own app, so take our word for it with that in mind. Shottr on a Mac and Ksnip or Flameshot on Linux are other good places to look.</p>
<h2 id="oddsnap-on-mac-and-linux">OddSnap on Mac and Linux</h2>
<ol>
<li><a href="/downloads/">Download OddSnap</a> for your system.</li>
<li>Press <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac, or <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on Linux.</li>
<li>Drag over an area, add arrows, text, or blur, and copy or save it.</li>
</ol>
<p>If you liked that a .greenshot file could be opened and changed again, this will feel familiar. Open a saved screenshot in OddSnap, and what you drew can still be moved, recolored, or removed.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/change-later-still.webp" /><img src="/assets/site/change-later.webp" alt="Moving an arrow in a screenshot that was already saved in OddSnap" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>It also does things the stable Greenshot doesn&#39;t list, such as recording your screen, and it can scroll in any app. In Greenshot, scrolling is only for Internet Explorer.</p>
<p>It doesn&#39;t have Greenshot&#39;s direct links to Jira and Confluence, so there you&#39;d paste the picture yourself. On Linux, copying text needs Tesseract, and recording on Wayland needs GStreamer, both from your software manager.</p>
<h2 id="your-old-shortcuts">Your old shortcuts</h2>
<p>Greenshot uses <span class="press"><kbd>PrtSc</kbd></span> for an area, <span class="press"><kbd>Alt</kbd>+<kbd>PrtSc</kbd></span> for a window, <span class="press"><kbd>Ctrl</kbd>+<kbd>PrtSc</kbd></span> for the whole screen, and <span class="press"><kbd>Shift</kbd>+<kbd>PrtSc</kbd></span> for the last area again. In OddSnap you can give each of these a shortcut in settings, under <strong>Tools</strong>.</p>
<p>Your system has its own keys too:</p>
<ul>
<li><strong>Mac:</strong> <span class="press"><kbd>Shift</kbd>+<kbd>Cmd</kbd>+<kbd>4</kbd></span> for an area, the same and then <span class="press"><kbd>Space</kbd></span> for a window, <span class="press"><kbd>Shift</kbd>+<kbd>Cmd</kbd>+<kbd>3</kbd></span> for the whole screen.</li>
<li><strong>GNOME:</strong> <span class="press"><kbd>Print</kbd></span> for the tool, <span class="press"><kbd>Alt</kbd>+<kbd>Print</kbd></span> for a window, <span class="press"><kbd>Shift</kbd>+<kbd>Print</kbd></span> for the whole screen.</li>
<li><strong>KDE Plasma:</strong> <span class="press"><kbd>Meta</kbd>+<kbd>Shift</kbd>+<kbd>Print</kbd></span> for an area, <span class="press"><kbd>Meta</kbd>+<kbd>Print</kbd></span> for a window, <span class="press"><kbd>Shift</kbd>+<kbd>Print</kbd></span> for the whole desktop.</li>
</ul>
<h2 id="how-they-compare">How they compare</h2>
<div class="wide"><table>
<thead>
<tr>
<th>App</th>
<th>Runs on</th>
<th>Price</th>
<th>Blur or cover</th>
<th>Change drawings after saving</th>
<th>Copies text</th>
</tr>
</thead>
<tbody><tr>
<td>Greenshot</td>
<td>Windows, older Mac version</td>
<td>Free, $1.99 on Mac</td>
<td>Yes</td>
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
<td>Shottr</td>
<td>Mac</td>
<td>Free, $12 for work</td>
<td>Yes</td>
<td>Not mentioned</td>
<td>Yes</td>
</tr>
<tr>
<td>Ksnip</td>
<td>Windows, Mac, Linux</td>
<td>Free</td>
<td>Yes</td>
<td>Not mentioned</td>
<td>With a plug-in, not on Mac</td>
</tr>
<tr>
<td>Flameshot</td>
<td>Windows, Mac, Linux</td>
<td>Free</td>
<td>Yes</td>
<td>Not mentioned</td>
<td>No</td>
</tr>
<tr>
<td>Spectacle</td>
<td>Linux</td>
<td>Free</td>
<td>Yes</td>
<td>Not mentioned</td>
<td>Yes, since Plasma 6.6</td>
</tr>
<tr>
<td>macOS Screenshot</td>
<td>Mac</td>
<td>Comes with the Mac</td>
<td>Not mentioned</td>
<td>Not mentioned</td>
<td>In Preview</td>
</tr>
</tbody></table></div>
<p>Prices are from December 2026. &quot;Not mentioned&quot; means we didn&#39;t find it on the app&#39;s pages, not that it&#39;s missing for sure.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Shottr</strong> (Mac) is small and made for marking up screenshots, with scrolling and a ruler. It&#39;s free to use, asks for money after 30 days, and needs a license for work.</p>
<p><strong>Ksnip</strong> (Linux) opens your capture in a window with the tools around it, much like Greenshot. Its last stable version is from March 2023, and its maker is looking for help. On Wayland it can&#39;t use global shortcuts. More in <a href="/blog/screenshots-on-wayland/">screenshots on Wayland</a>.</p>
<p><strong>Flameshot</strong> (both) puts the drawing tools right on the area you select. Version 15 came out in November 2026. See <a href="/blog/flameshot-alternatives/">Flameshot alternatives</a> for what it leaves out.</p>
<p><strong>Spectacle</strong> (Linux) comes from KDE. It draws, blurs, records, and copies text, and on Plasma you may have it already.</p>
<h2 id="who-should-stay-with-greenshot">Who should stay with Greenshot</h2>
<p>Stay if you&#39;re happy with it on Windows. It&#39;s free, it&#39;s looked after, and its links to Jira, Confluence, and Dropbox are hard to beat for office work. Test versions of 1.4 can also find text you type and cover it.</p>
<p>The Mac version is a small risk at $1.99. It captures, highlights, and hides parts of a picture, and the money helps the project. But its own description warns that it&#39;s &quot;NOT as feature-rich as you might expect.&quot;</p>
<h2 id="questions">Questions</h2>
<h3 id="can-i-open-greenshot-files-on-a-mac-or-on-linux">Can I open .greenshot files on a Mac or on Linux?</h3>
<p>Don&#39;t count on it. Before you move, open the ones you need in Greenshot on Windows and save them as PNG.</p>
<h3 id="is-greenshot-still-maintained">Is Greenshot still maintained?</h3>
<p>On Windows, yes. The latest stable version is from October 19, 2026. The Mac version hasn&#39;t had an update since June 29, 2020.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li>Greenshot: <a href="https://getgreenshot.org/downloads/" target="_blank" rel="noopener noreferrer">downloads</a>, <a href="https://github.com/greenshot/greenshot/blob/main/docs/capture-user-guide.md" target="_blank" rel="noopener noreferrer">guide to capturing</a>, <a href="https://github.com/greenshot/greenshot/blob/main/docs/changelogs/CHANGELOG-1.3.md" target="_blank" rel="noopener noreferrer">changes in 1.3</a>, and <a href="https://github.com/greenshot/greenshot/blob/main/docs/vNext/hiding-text.md" target="_blank" rel="noopener noreferrer">hiding text in test versions</a></li>
<li><a href="https://apps.apple.com/us/app/greenshot/id1103915944" target="_blank" rel="noopener noreferrer">Greenshot in the Mac App Store</a></li>
<li><a href="https://support.apple.com/en-us/102646" target="_blank" rel="noopener noreferrer">Take a screenshot on Mac, Apple</a></li>
<li><a href="https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html" target="_blank" rel="noopener noreferrer">Screenshots, GNOME</a> and <a href="https://github.com/KDE/spectacle/blob/master/desktop/org.kde.spectacle.desktop.cmake" target="_blank" rel="noopener noreferrer">Spectacle&#39;s shortcuts, KDE</a></li>
<li><a href="https://shottr.cc/" target="_blank" rel="noopener noreferrer">Shottr</a>, <a href="https://github.com/ksnip/ksnip" target="_blank" rel="noopener noreferrer">Ksnip</a>, and <a href="https://github.com/flameshot-org/flameshot/releases" target="_blank" rel="noopener noreferrer">Flameshot&#39;s releases</a></li>
</ul>
</footer>`};export{e as default};
