const e={html:`<p>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span> in OddSnap, choose <strong>GIF</strong>, and drag over the part you want to show. When you stop, you have a GIF that you can paste into a chat, an email, or a bug report.</p>
<p>You don&#39;t need to record a video first and convert it.</p>
<h2 id="record-a-gif">Record a GIF</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/format-still.webp" /><img src="/assets/site/format.webp" alt="Choosing between GIF and video formats before recording" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Install OddSnap</a>. It&#39;s free, and GIFs work right away without any other download.</li>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span> on a Mac.</li>
<li>Choose <strong>GIF</strong> in the bar at the top of the screen.</li>
<li>Drag over the area.</li>
<li>Do what you want to show, then press <strong>Stop</strong>.</li>
</ol>
<p>If you make GIFs all the time, set a shortcut for <strong>Record GIF</strong> in settings under <strong>Tools</strong>. Then GIF is already chosen when you start.</p>
<h2 id="keep-it-small">Keep it small</h2>
<p>A GIF gets large quickly, because it stores picture after picture. These help:</p>
<ul>
<li><strong>Record a small area.</strong> One button and the menu it opens, not the whole window. Half the width and half the height is a quarter of the pixels.</li>
<li><strong>Keep it short.</strong> Practice once, then record. Five seconds are enough for most things.</li>
<li><strong>Move less.</strong> Scrolling and videos in the background change every pixel.</li>
<li><strong>Lower the resolution.</strong> In settings, under <strong>Recording</strong>, you can limit it to 720p or 480p.</li>
</ul>
<p>Know the limit of the place you send it to. GitHub, for example, takes GIFs up to 10 MB. If yours is too large, choose <strong>Make smaller</strong> in OddSnap and pick a size. That needs FFmpeg, a free helper that OddSnap can download for you.</p>
<h2 id="make-people-see-what-you-mean">Make people see what you mean</h2>
<p>A GIF starts by itself and repeats, so nobody knows where the beginning is. Wait a second before the first click, and a second at the end, so there is a clear pause.</p>
<p>You can also turn on <strong>Show clicks</strong> and <strong>Show keys</strong>. Every click gets a ring, and your shortcuts appear at the bottom. On Linux with Wayland this isn&#39;t available, because apps can&#39;t see clicks and keys there.</p>
<h2 id="gif-or-video">GIF or video?</h2>
<div class="wide"><table>
<thead>
<tr>
<th>Use a GIF for</th>
<th>Use a video for</th>
</tr>
</thead>
<tbody><tr>
<td>Something under ten seconds or so</td>
<td>Anything longer</td>
</tr>
<tr>
<td>Places that don&#39;t play videos</td>
<td>Chat apps, which play them fine</td>
</tr>
<tr>
<td>One click, one bug, one animation</td>
<td>Anything where sound matters</td>
</tr>
</tbody></table></div>
<p>A GIF never has sound. If you want to talk, <a href="/blog/record-screen-with-sound/">record a video with sound</a>. And if a video is too large, you can <a href="/blog/make-video-smaller-for-discord/">make it fit</a>, which often looks better than a GIF of the same size. In OddSnap, you only choose MP4 instead of GIF in the same bar. Video needs FFmpeg too.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Windows 11.</strong> Record with Snipping Tool (<span class="press"><kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd></span>), then choose <strong>GIF</strong>, pick low or high quality, and save it. It uses the first 30 seconds at most.</p>
<p><strong>Mac.</strong> The built-in recorder saves .mov videos. Apple&#39;s page about it doesn&#39;t mention GIFs. CleanShot X can record them, and is a paid app.</p>
<p><strong>Linux with KDE.</strong> Spectacle can record a GIF. Its own list calls the format &quot;compatible, but inefficient&quot; and offers animated WebP as the better one. That&#39;s good advice if the place you send it to can show WebP.</p>
<h2 id="questions">Questions</h2>
<h3 id="why-does-my-gif-look-grainy">Why does my GIF look grainy?</h3>
<p>The format can only use 256 colors in a picture. Buttons and text look fine, but photos and soft color changes turn into dots or stripes. Record those as a video.</p>
<h3 id="can-i-record-a-gif-without-showing-my-whole-screen">Can I record a GIF without showing my whole screen?</h3>
<p>Yes, you always choose the area yourself. Still look at what&#39;s in it: a notification that pops up there is recorded too. Turn on Do Not Disturb first.</p>
<h3 id="does-it-work-offline">Does it work offline?</h3>
<p>Yes. OddSnap makes the GIF on your computer and uploads nothing unless you choose to.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Use Snipping Tool to capture screenshots, Microsoft</a></li>
<li><a href="https://support.apple.com/en-us/102618" target="_blank" rel="noopener noreferrer">Record the screen on Mac, Apple</a></li>
<li><a href="https://github.com/KDE/spectacle/blob/master/src/VideoFormatModel.cpp" target="_blank" rel="noopener noreferrer">Formats in Spectacle, KDE</a></li>
<li><a href="https://cleanshot.com/features" target="_blank" rel="noopener noreferrer">CleanShot X features</a></li>
<li><a href="https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files" target="_blank" rel="noopener noreferrer">Attaching files, GitHub</a></li>
<li><a href="https://www.w3.org/Graphics/GIF/spec-gif89a.txt" target="_blank" rel="noopener noreferrer">GIF89a specification, W3C</a></li>
</ul>
</footer>`};export{e as default};
