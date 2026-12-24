const e={html:`<p>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd></span> in OddSnap and click any spot on your screen, and its color code is copied. To measure something, choose the ruler and drag from one side to the other.</p>
<p>Both work on anything you can see: a website, a photo, a paused video, or an app that you can&#39;t look into.</p>
<h2 id="copy-a-color">Copy a color</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/color-picker-still.webp" /><img src="/assets/site/color-picker.webp" alt="Zooming in on a pixel to copy its color" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Install OddSnap</a>. It&#39;s free for Windows, Mac, and Linux.</li>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd></span> on a Mac.</li>
<li>Move the pointer over the color. The magnifier shows the single pixels.</li>
<li>Click. The color code is copied, six characters like <code>3B82F6</code>.</li>
</ol>
<p>OddSnap copies it without the # in front. Type it yourself if you need one. Every color you pick stays in the history, so you can collect a whole set first and copy them again later.</p>
<h2 id="measure-something">Measure something</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/ruler-still.webp" /><img src="/assets/site/ruler.webp" alt="Measuring a distance in pixels with the ruler" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> and choose <strong>Ruler</strong> in the toolbar. If you don&#39;t see it, look in the menu with more tools.</li>
<li>Drag from one edge to the other.</li>
<li>Read the label next to the line. It shows the length, the width and height, and the angle.</li>
</ol>
<p>Hold <span class="press"><kbd>Shift</kbd></span> while you drag to keep the line perfectly straight. If you drag from corner to corner, you get the width and height of a box in one go.</p>
<p>The line is part of the picture if you now take a screenshot. That&#39;s useful to show somebody that a button is 4 pixels too far to the left. If you measure often, give the ruler its own shortcut in settings under <strong>Tools</strong>.</p>
<h2 id="why-the-color-isn-t-what-you-expected">Why the color isn&#39;t what you expected</h2>
<ul>
<li><strong>You hit the edge of a letter.</strong> Letters have soft edges in mixed colors. Zoom in on the page and pick from the middle of a thick stroke.</li>
<li><strong>The pointer changed it.</strong> Many buttons get another color when you point at them. <a href="/blog/screenshot-windows-11/">Take a screenshot</a> with the pointer somewhere else, then pick from that.</li>
<li><strong>It&#39;s a photo or a gradient.</strong> Two pixels next to each other are rarely the same. Pick a few and choose the one in the middle.</li>
<li><strong>It&#39;s a compressed picture.</strong> JPEG files and videos change colors a little. If you need the exact color of a logo, ask for the original file.</li>
<li><strong>It&#39;s see-through.</strong> You always get the mix that you see, not the color that somebody typed in.</li>
</ul>
<h2 id="why-the-size-isn-t-what-you-expected">Why the size isn&#39;t what you expected</h2>
<p>Screens with a scale of 125%, 150%, or more draw everything with extra pixels. A button that&#39;s 100 pixels wide in the design covers 150 pixels of the screen at 150%. The zoom of your browser does the same again.</p>
<p>To compare with a design, set the browser zoom to 100% and divide by the scale of your screen. For example, 150 measured pixels at 150% are 100 in the design.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Windows.</strong> PowerToys is free, from Microsoft, and has both. <span class="press"><kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd></span> opens its color picker, which offers more formats than OddSnap, and even your own. <span class="press"><kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd></span> opens the ruler. It finds edges by itself, so for the space between two things you only have to point there. If you do this all day on Windows, it&#39;s a very good choice. Snipping Tool has a color picker as well, but only on Copilot+ PCs.</p>
<p><strong>Mac.</strong> Digital Color Meter comes with macOS. It shows the color under the pointer, and <span class="press"><kbd>Shift</kbd>+<kbd>Cmd</kbd>+<kbd>C</kbd></span> copies it as text. You can change the color space there, which matters if you work with exact colors.</p>
<p><strong>A website you can inspect.</strong> Right-click the element and choose <strong>Inspect</strong>. You see the real color and size from the code, without any guessing.</p>
<h2 id="questions">Questions</h2>
<h3 id="how-do-i-turn-the-code-into-rgb">How do I turn the code into RGB?</h3>
<p>The six characters are three pairs: red, green, and blue. Each goes from 00 to FF, which is 0 to 255. So <code>FF0000</code> is 255, 0, 0, a pure red. Most design apps accept both.</p>
<h3 id="can-i-get-a-color-from-a-photo-of-a-real-thing">Can I get a color from a photo of a real thing?</h3>
<p>You get the color in the photo. The light and the camera changed it, so don&#39;t buy paint with it.</p>
<h3 id="can-i-measure-in-inches-or-centimeters">Can I measure in inches or centimeters?</h3>
<p>OddSnap measures in pixels. PowerToys can also show inches, centimeters, and millimeters.</p>
<p>If you want to point out what you measured, see how to <a href="/blog/screenshot-a-menu-or-tooltip/">take a screenshot of a menu before it closes</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://learn.microsoft.com/en-us/windows/powertoys/color-picker" target="_blank" rel="noopener noreferrer">Color Picker, PowerToys</a></li>
<li><a href="https://learn.microsoft.com/en-us/windows/powertoys/screen-ruler" target="_blank" rel="noopener noreferrer">Screen Ruler, PowerToys</a></li>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Use Snipping Tool to capture screenshots, Microsoft</a></li>
<li><a href="https://support.apple.com/en-gb/guide/digital-color-meter/welcome/mac" target="_blank" rel="noopener noreferrer">Digital Color Meter User Guide, Apple</a></li>
</ul>
</footer>`};export{e as default};
