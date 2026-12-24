const e={html:`<p>No, not for anything that matters. Blurred and pixelated text can sometimes be worked out again, and a solid box over the text is the safe way.</p>
<p>For a face in the background or a messy desktop, blur is fine. For a password, a card number, or an address, it isn&#39;t.</p>
<h2 id="why-blur-can-be-undone">Why blur can be undone</h2>
<p>Blur doesn&#39;t remove the text. It mixes the pixels together, and the result still depends on what was there before. A blurred 8 looks a little different from a blurred 3.</p>
<p>Nobody has to turn the blur back into sharp letters. They can guess:</p>
<ol>
<li>Write a possible text in the same font and size.</li>
<li>Blur it the same way.</li>
<li>Compare it with your picture.</li>
<li>Try the next one, until one fits.</li>
</ol>
<p>A computer does this very quickly. And the shorter the text, the fewer guesses it takes. A PIN with four digits has only 10,000 possibilities.</p>
<h2 id="has-anyone-really-done-it">Has anyone really done it?</h2>
<p>Yes, with public tools and tests.</p>
<p>The security company Bishop Fox released a free tool called Unredacter in 2022. It reads pixelated text by guessing it letter by letter. Their advice is to cover text with black bars and nothing else.</p>
<p>The makers of the screenshot tool Greenshot tried the guessing on their own effects. They hid a number with four digits and gave the computer 2,000 numbers to choose from. With blur, it found the right one at every strength they tried. Pixelating held up only with very large blocks. Their docs recommend a filled box for short secrets.</p>
<p>It doesn&#39;t always work. The attacker has to know or guess the font and the size, and long text is harder. But you can&#39;t see from your picture whether it would hold, and the fonts in well-known apps are no secret.</p>
<h2 id="what-about-blur-with-extra-noise">What about blur with extra noise?</h2>
<p>Some apps mix random changes into the blur or the blocks. Greenshot does, and CleanShot X says the same about its pixelate tool. That is better than a plain effect, because the result can&#39;t be calculated back exactly. But Greenshot&#39;s guessing test above worked in spite of the noise.</p>
<h2 id="what-to-use-for-what">What to use for what</h2>
<div class="wide"><table>
<thead>
<tr>
<th>What you hide</th>
<th>Use</th>
</tr>
</thead>
<tbody><tr>
<td>Passwords, PINs, keys</td>
<td>A solid box, or leave it out of the picture</td>
</tr>
<tr>
<td>Card, bank, and phone numbers</td>
<td>A solid box</td>
</tr>
<tr>
<td>Names, emails, addresses</td>
<td>A solid box</td>
</tr>
<tr>
<td>Text that only distracts</td>
<td>Blur is fine</td>
</tr>
<tr>
<td>The background, to draw attention to something</td>
<td>Blur is fine</td>
</tr>
</tbody></table></div>
<p>Make the box longer than the text. If it ends exactly where the word ends, it tells people how long the word is. That can be enough to choose between two names.</p>
<h2 id="how-to-do-it-in-oddsnap">How to do it in OddSnap</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/blackout-still.webp" /><img src="/assets/site/blackout.webp" alt="Black out and blur in a screenshot" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>OddSnap has both tools, next to each other. <strong>Blur</strong> turns the area into blocks, so everything above is true for it as well. <strong>Black out</strong> replaces it with solid black.</p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac.</li>
<li>Choose <strong>Black out</strong> and drag over the text.</li>
<li>Take the screenshot.</li>
</ol>
<p>OddSnap can keep your drawings changeable, so you can move an arrow later. That doesn&#39;t apply to what you black out: it&#39;s gone for good. If you do it later, in a picture you already saved, OddSnap asks whether to delete the original too. If you have the same words to hide every day, it can <a href="/blog/hide-private-info-in-screenshots/">cover them by itself</a>, always with solid black.</p>
<p>It&#39;s free for Windows, Mac, and Linux. You can <a href="/downloads/">get it here</a>.</p>
<h2 id="other-ways-to-get-it-wrong">Other ways to get it wrong</h2>
<ul>
<li><strong>A marker that isn&#39;t solid.</strong> A highlighter or a brush that lets a little through leaves the text in the picture.</li>
<li><strong>Black text on black</strong> in a document. Select it, and there it is. Bishop Fox warns about this one too.</li>
<li><strong>A box in a document.</strong> In Word or a slide, the box is an object on top of the text. Turn it into a picture first.</li>
<li><strong>Cropping with old software.</strong> In 2023, Snipping Tool on Windows 11 could leave the cropped part inside the saved file. Microsoft fixed it in March of that year. Pictures cropped before then may still contain it.</li>
</ul>
<h2 id="questions">Questions</h2>
<h3 id="can-i-make-the-blur-stronger-instead">Can I make the blur stronger instead?</h3>
<p>It helps less than you&#39;d think. In Greenshot&#39;s test, blur failed at every strength up to the full height of the text. If you want it stronger, you want a box.</p>
<h3 id="is-it-safe-to-swirl-the-text-or-paint-over-it">Is it safe to swirl the text or paint over it?</h3>
<p>Swirling only moves the pixels around. Painting is fine if the brush is solid and nothing shows between the strokes.</p>
<h3 id="can-someone-unblur-a-picture-i-sent-years-ago">Can someone unblur a picture I sent years ago?</h3>
<p>Possibly, if it&#39;s text and they have the picture. If a password was in there, change it.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://github.com/greenshot/greenshot/blob/main/docs/vNext/hiding-text.md" target="_blank" rel="noopener noreferrer">Hiding text, Greenshot</a></li>
<li><a href="https://bishopfox.com/blog/unredacter-tool-never-pixelation" target="_blank" rel="noopener noreferrer">Never use pixelation for redacting text, Bishop Fox</a></li>
<li><a href="https://cleanshot.com/features" target="_blank" rel="noopener noreferrer">CleanShot X features</a></li>
<li><a href="https://www.bleepingcomputer.com/news/microsoft/microsoft-fixes-acropalypse-privacy-bug-in-windows-11-snipping-tool/" target="_blank" rel="noopener noreferrer">Microsoft fixes the &quot;aCropalypse&quot; bug in Snipping Tool, BleepingComputer</a></li>
</ul>
</footer>`};export{e as default};
