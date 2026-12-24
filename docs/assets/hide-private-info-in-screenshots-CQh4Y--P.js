const e={html:`<p>Type the words you never want to show into OddSnap once, and it blacks them out in every screenshot you take from then on. For anything else, draw a black box over it before you send the picture.</p>
<p>The first way is for what comes back every day, like your name or email address. The second is for what you notice in this one picture.</p>
<h2 id="let-oddsnap-cover-it">Let OddSnap cover it</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/private-still.webp" /><img src="/assets/site/private.webp" alt="Private info in a screenshot, covered before it is saved" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Install OddSnap</a>. It&#39;s free for Windows, Mac, and Linux.</li>
<li>Open settings, go to <strong>Capture</strong>, and turn on <strong>Hide private info</strong>.</li>
<li>Type your words under <strong>Words to hide</strong>, with commas between them. A star stands for anything, so <code>*@gmail.com</code> covers every Gmail address.</li>
<li>Turn on <strong>Find private info by itself</strong> if you want it to look for more.</li>
</ol>
<p>A good list to start with: your full name, your username, your street, your company, and the names of clients.</p>
<p>With the last switch on, OddSnap also looks for email addresses, phone, card, and bank numbers, IP addresses, passwords, and keys. It can&#39;t know which words are names or street addresses, so you have to type those.</p>
<p>Everything is covered before the picture is copied, saved, or uploaded. If OddSnap can&#39;t read the text in a screenshot, it tells you and doesn&#39;t upload it by itself.</p>
<p><strong>Know the limits.</strong> It can miss very small or unusual text, and it doesn&#39;t cover recordings. Look at the picture before you send it.</p>
<h2 id="cover-something-by-hand">Cover something by hand</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/blackout-still.webp" /><img src="/assets/site/blackout.webp" alt="Drawing a black box over a part of a screenshot" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac.</li>
<li>Choose <strong>Black out</strong> in the toolbar and drag over what you want to hide.</li>
<li>Take the screenshot as usual.</li>
</ol>
<p>Is the picture already saved? Open it in the editor and do the same. OddSnap then asks if you want to delete the original too, because that one still shows everything.</p>
<p>Use <strong>Black out</strong> and not <strong>Blur</strong>. Blur looks friendlier, but blurred text can sometimes be worked out. The reason is in <a href="/blog/is-blur-enough-to-hide-text/">is blur enough to hide text</a>.</p>
<h2 id="the-places-people-forget">The places people forget</h2>
<p>You cover the email address in the middle, and it&#39;s still at the top. Go through this list before you send:</p>
<ul>
<li><strong>Browser tabs and the address bar.</strong> Tab titles show what else you&#39;re doing. A long address can contain a key that opens the page for anyone.</li>
<li><strong>Your account picture and name</strong> in the corner of an app.</li>
<li><strong>Notifications</strong> that popped up at the wrong moment.</li>
<li><strong>The taskbar or Dock,</strong> and windows behind the one you mean.</li>
<li><strong>The side of a chat or inbox,</strong> with other people&#39;s names and first lines.</li>
<li><strong>File paths.</strong> The folder with your files often has your name in it.</li>
<li><strong>The file name.</strong> Some apps put the title of the window in it.</li>
<li><strong>QR codes and barcodes.</strong> A ticket or a login code still works in a picture.</li>
</ul>
<p>The easiest fix is to capture less. If you drag over only the part that matters, there is much less to hide.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Windows 11.</strong> In Snipping Tool, choose <strong>Text actions</strong>, then <strong>Quick redact</strong>. It hides email addresses and phone numbers, so do names, card numbers, and everything else by hand.</p>
<p><strong>Snagit</strong> finds more kinds than OddSnap does, such as faces, street addresses, and dates. It costs $39 a year. If you hide faces or addresses all day, that can be worth it.</p>
<p><strong>Any picture editor</strong> works too, if you draw a filled box in a solid color and save the result as a new picture.</p>
<h2 id="questions">Questions</h2>
<h3 id="can-someone-remove-the-black-box">Can someone remove the black box?</h3>
<p>Not from a normal picture. The black pixels replace the ones that were there. It&#39;s different in files that keep each object apart, like a Word document, a slide, or some PDFs. There the box only lies on top, and anyone can move it. Send a picture instead.</p>
<h3 id="does-oddsnap-send-my-screenshots-somewhere-to-find-private-info">Does OddSnap send my screenshots somewhere to find private info?</h3>
<p>No. It reads the text on your computer, and nothing is uploaded unless you choose to.</p>
<h3 id="i-already-sent-it-what-now">I already sent it. What now?</h3>
<p>Delete the message if you can, but act as if somebody saw it. Change a password, and replace a key. If it was a card number, call your bank. If you used a site for uploads, check whether <a href="/blog/lightshot-alternatives/">the picture is public</a> and ask them to remove it.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Use Snipping Tool to capture screenshots, Microsoft</a></li>
<li><a href="https://www.techsmith.com/snagit/features/smart-redact/" target="_blank" rel="noopener noreferrer">Smart Redact, Snagit</a> and <a href="https://www.techsmith.com/store/snagit" target="_blank" rel="noopener noreferrer">Snagit prices</a></li>
<li><a href="https://github.com/greenshot/greenshot/blob/main/docs/vNext/hiding-text.md" target="_blank" rel="noopener noreferrer">Hiding text, Greenshot</a></li>
<li><a href="https://bishopfox.com/blog/unredacter-tool-never-pixelation" target="_blank" rel="noopener noreferrer">Never use pixelation for redacting text, Bishop Fox</a></li>
</ul>
</footer>`};export{e as default};
