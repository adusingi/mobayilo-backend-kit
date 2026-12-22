/* mobayilo-backend-kit (https://github.com/adusingi/mobayilo-backend-kit): the script of the site, Apache-2.0.
   Each page works without it. It adds the Copy buttons, the pager of the code deck,
   the filter of the crate menu and the "On this page" marker. It writes no HTML. */
(function () {
  'use strict';

  // Copy buttons: hidden without the script, so a command is plain text.
  function wireCopy() {
    for (const button of document.querySelectorAll('.copy[data-copy]')) {
      button.hidden = false;
      let timer = null;
      button.addEventListener('click', () => {
        const done = (words, mark) => {
          button.textContent = words;
          button.toggleAttribute('data-done', mark);
          clearTimeout(timer);
          timer = setTimeout(() => { button.textContent = 'Copy'; button.removeAttribute('data-done'); }, 1800);
        };
        if (!navigator.clipboard) { done('Select it', false); return; }
        navigator.clipboard.writeText(button.dataset.copy).then(() => done('Copied', true), () => done('Select it', false));
      });
    }
  }

  // The code deck: without the script every step shows; with it, one at a time.
  function wireDeck() {
    for (const deck of document.querySelectorAll('[data-deck]')) {
      const steps = new Set([...deck.querySelectorAll('[data-slide]')].map((el) => el.dataset.slide));
      const total = steps.size;
      const count = deck.querySelector('.count strong');
      let current = 0;
      const show = (index) => {
        current = (index + total) % total;
        for (const el of deck.querySelectorAll('[data-slide]')) el.classList.toggle('is-on', el.dataset.slide === String(current));
        if (count) count.textContent = String(current + 1).padStart(2, '0');
      };
      deck.classList.add('deck-on');
      deck.querySelector('.pager').hidden = false;
      for (const button of deck.querySelectorAll('[data-step]')) {
        button.addEventListener('click', () => show(current + Number(button.dataset.step)));
      }
      show(0);
    }
  }

  // The filter of the crate menu: it hides the crates and areas that do not match.
  function wireFilter() {
    const input = document.querySelector('[data-filter]');
    if (!input) return;
    input.closest('label').hidden = false;
    const menu = input.closest('nav');
    input.addEventListener('input', () => {
      const words = input.value.trim().toLowerCase();
      for (const group of menu.querySelectorAll('.side-group')) {
        const area = group.querySelector('.side-area').textContent.toLowerCase();
        let any = false;
        for (const item of group.querySelectorAll('li')) {
          const hit = !words || area.includes(words) || item.textContent.toLowerCase().includes(words);
          item.hidden = !hit;
          any = any || hit;
        }
        group.hidden = !any;
      }
    });
  }

  // "On this page": the section that is read now.
  function wireToc() {
    const links = [...document.querySelectorAll('.d-toc a')];
    if (!links.length || !('IntersectionObserver' in window)) return;
    const byId = new Map(links.map((a) => [a.hash.slice(1), a]));
    const mark = (id) => { for (const a of links) a.classList.toggle('is-on', a === byId.get(id)); };
    const observer = new IntersectionObserver((entries) => {
      const seen = entries.filter((e) => e.isIntersecting).sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
      if (seen.length) mark(seen[0].target.id);
    }, { rootMargin: '0px 0px -70% 0px' });
    for (const id of byId.keys()) {
      const heading = document.getElementById(id);
      if (heading) observer.observe(heading);
    }
    mark(links[0].hash.slice(1));
  }

  document.addEventListener('DOMContentLoaded', () => { wireCopy(); wireDeck(); wireFilter(); wireToc(); });
})();
