// Turns each tab list into an ARIA tab set with arrow-key navigation; without scripts the lists stay hidden and every panel shows.
(function () {
  for (const list of document.querySelectorAll('[role="tablist"]')) {
    const tabs = [...list.querySelectorAll('[role="tab"]')];
    const showcase = list.closest('.showcase');
    const panel = tab => document.getElementById(tab.getAttribute('aria-controls'));
    const select = (tab, focus) => {
      for (const other of tabs) {
        const selected = other === tab;
        other.setAttribute('aria-selected', selected);
        other.tabIndex = selected ? 0 : -1;
        panel(other).hidden = !selected;
      }
      if (focus) tab.focus();
      if (showcase && focus) history.replaceState(null, '', '#' + panel(tab).id);
    };
    const linked = () => {
      const target = document.getElementById(location.hash.slice(1));
      return target && tabs.find(tab => panel(tab).contains(target));
    };
    tabs.forEach((tab, index) => {
      tab.addEventListener('click', () => select(tab, !!showcase));
      tab.addEventListener('keydown', event => {
        const last = tabs.length - 1, back = index ? index - 1 : last, ahead = index === last ? 0 : index + 1;
        const next = { ArrowLeft: back, ArrowUp: back, ArrowRight: ahead, ArrowDown: ahead, Home: 0, End: last }[event.key];
        if (next === undefined) return;
        event.preventDefault();
        select(tabs[next], true);
      });
    });
    addEventListener('hashchange', () => {
      const tab = linked();
      if (!tab) return;
      select(tab);
      showcase?.scrollIntoView();
    });
    select(linked() || tabs.find(tab => tab.getAttribute('aria-selected') === 'true') || tabs[0]);
    list.hidden = false;
    if (showcase) {
      const mobile = matchMedia('(max-width: 850px)');
      const orient = () => list.setAttribute('aria-orientation', mobile.matches ? 'horizontal' : 'vertical');
      mobile.addEventListener('change', orient);
      orient();
      if (linked()) showcase.scrollIntoView({ behavior: 'instant' });
    }
  }
})();
