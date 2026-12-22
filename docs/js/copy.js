// Shows the copy button beside a command where the clipboard is available, and confirms each copy with a check mark.
(function () {
  if (!navigator.clipboard) return;
  for (const button of document.querySelectorAll('.cmd .copy')) {
    const code = button.parentElement.querySelector('code');
    let timer = 0;
    button.addEventListener('click', () => {
      navigator.clipboard.writeText(code.textContent).then(() => {
        button.dispatchEvent(new CustomEvent('commandcopied', { bubbles: true, detail: code.textContent }));
        button.classList.add('done');
        clearTimeout(timer);
        timer = setTimeout(() => button.classList.remove('done'), 1600);
      }, () => {});
    });
    button.hidden = false;
  }
})();
