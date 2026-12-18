// Plays a showcase loop only while it is on screen and in the current theme, drawing the pointer from the take's click cues, a keycap from its key cues, and the step captions on its clock; under reduced motion the poster stands in.
(function () {
  const loops = document.querySelectorAll('video.loop');
  if (!('IntersectionObserver' in window)) {
    loops.forEach(video => { video.poster = video.dataset.poster; });
    return;
  }
  // A hidden theme's video never intersects, so only the posters a reader can reach are fetched.
  const near = new IntersectionObserver(entries => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) continue;
      target.poster = target.dataset.poster;
      near.unobserve(target);
    }
  }, { rootMargin: '600px' });
  loops.forEach(video => near.observe(video));
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const move = 0.5, lead = 0.08, keyHold = 1.4;
  const ease = p => (p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2);

  function place(el, x, y) {
    el.style.left = x * 100 + '%';
    el.style.top = y * 100 + '%';
  }

  function caption(box) {
    const el = box.querySelector('.loop-cap');
    const steps = box.dataset.captions.split('|').map(step => {
      const at = step.indexOf(' ');
      return { t: Number(step.slice(0, at)), text: step.slice(at + 1) };
    });
    let shown = -1;
    return t => {
      let i = 0;
      while (i + 1 < steps.length && t >= steps[i + 1].t) i++;
      if (i === shown) return;
      shown = i;
      const count = document.createElement('span');
      count.className = 'n';
      count.textContent = i + 1 + '/' + steps.length;
      el.replaceChildren(count, steps[i].text);
    };
  }

  function attach(video, cursor, ripple, keycap, showCaption) {
    const steps = [], keys = [];
    for (const cue of video.dataset.cues.split(',')) {
      const [t, x, y] = cue.trim().split(' ');
      if (x === 'key') keys.push({ t: Number(t), text: y });
      else steps.push({ t: Number(t), x: Number(x), y: Number(y) });
    }
    let clicked = -1, last = 0, frame = 0;

    function render() {
      const t = video.currentTime;
      showCaption(t);
      const key = keys.findLast(k => t >= k.t && t < k.t + keyHold);
      keycap.textContent = key ? key.text : '';
      keycap.classList.toggle('on', !!key);
      if (t < last) clicked = -1;
      last = t;
      let from = steps[steps.length - 1];
      for (let i = 0; i < steps.length; i++) {
        const step = steps[i], start = step.t - lead - move;
        if (t < start) break;
        if (t < step.t - lead) {
          const p = ease((t - start) / move);
          place(cursor, from.x + (step.x - from.x) * p, from.y + (step.y - from.y) * p);
          return;
        }
        if (i > clicked && t >= step.t) {
          clicked = i;
          place(ripple, step.x, step.y);
          ripple.classList.remove('on');
          void ripple.offsetWidth;
          ripple.classList.add('on');
        }
        from = step;
      }
      place(cursor, from.x, from.y);
    }

    function loop() {
      render();
      frame = requestAnimationFrame(loop);
    }

    video.addEventListener('playing', () => {
      cursor.style.visibility = 'visible';
      cancelAnimationFrame(frame);
      loop();
    });
    video.addEventListener('pause', () => cancelAnimationFrame(frame));
  }

  document.querySelectorAll('.show-img[data-captions]').forEach(box => {
    const stage = box.querySelector('.loop-stage');
    box.prepend(document.getElementById('loop-controls').content.cloneNode(true));
    const viewport = document.createElement('div');
    viewport.className = 'loop-viewport';
    box.append(viewport);
    viewport.append(stage);
    const zoom = box.querySelector('.loop-zoom');
    zoom.addEventListener('click', () => {
      const expanded = viewport.classList.toggle('zoomed');
      zoom.setAttribute('aria-pressed', expanded);
      if (expanded) box.scrollIntoView({ block: 'center', behavior: 'instant' });
      viewport.scrollLeft = (viewport.scrollWidth - viewport.clientWidth) / 2;
    });

    stage.insertAdjacentHTML('beforeend', '<span class="loop-ripple"></span><kbd class="loop-key" aria-hidden="true"></kbd><svg class="loop-cursor" viewBox="0 0 14 22" aria-hidden="true" style="visibility: hidden"><path d="M1 1v17.5l4.4-4.2 2.9 6.6 2.7-1.2-2.9-6.5H14z" fill="#000" stroke="#fff" stroke-width="1.3" stroke-linejoin="round"/></svg>');
    const ripple = stage.querySelector('.loop-ripple'), cursor = stage.querySelector('.loop-cursor'), keycap = stage.querySelector('.loop-key');
    const showCaption = caption(box);
    const play = box.querySelector('.loop-play');
    const playLabel = play.getAttribute('aria-label');
    let paused;
    let active;

    function sync() {
      const playing = !!active && !active.paused;
      play.classList.toggle('playing', playing);
      play.setAttribute('aria-label', playing ? play.dataset.pause : playLabel);
    }

    function update() {
      if (!active) return;
      if (paused ?? reduced.matches) active.pause();
      else active.play().catch(sync);
      sync();
    }

    play.addEventListener('click', () => {
      if (!active) box.scrollIntoView({ block: 'center', behavior: 'instant' });
      paused = !!active && !active.paused;
      update();
    });
    reduced.addEventListener('change', () => {
      if (reduced.matches && !paused) paused = undefined;
      update();
    });

    const visible = new IntersectionObserver(entries => {
      for (const { target, isIntersecting } of entries) {
        if (isIntersecting) {
          active = target;
          showCaption(active.currentTime);
          update();
        } else {
          target.pause();
          if (active === target) {
            active = null;
            cursor.style.visibility = 'hidden';
            keycap.classList.remove('on');
            sync();
          }
        }
      }
    });
    showCaption(0);
    stage.querySelectorAll('video.loop').forEach(video => {
      attach(video, cursor, ripple, keycap, showCaption);
      video.addEventListener('pause', sync);
      video.addEventListener('play', sync);
      visible.observe(video);
    });
  });
})();
