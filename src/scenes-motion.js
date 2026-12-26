// Decorative foreground only. The owner supplies a dedicated, DPR-scaled canvas
// and a clock that stops when the wallpaper is hidden or paused.
function createSceneMotion(canvas) {
  const ctx = canvas.getContext('2d');
  const tau = 2 * Math.PI;
  const counts = { sakura: 34, rain: 86, stars: 42, snow: 58, forest: 28, aurora: 26 };
  const fraction = n => n - Math.floor(n);
  // Deterministic offsets let the same animation resume after a resize.
  const particles = Array.from({ length: 86 }, (_, i) => ({
    side: i % 2 ? -1 : 1,
    lane: fraction((i + 1) * 0.61803399),
    phase: tau * fraction((i + 1) * 0.41421356),
    start: fraction((i + 1) * 0.75487767),
    depth: fraction((i + 1) * 0.32471796)
  }));

  function clear() {
    if (!ctx) return;
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.restore();
  }

  function dot(radius, color) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.arc(0, 0, radius, 0, tau);
    ctx.fill();
  }

  function petal(t, size) {
    ctx.rotate(t * 0.6 + Math.sin(t) * 0.5);
    ctx.scale(size, size * (0.52 + 0.36 * Math.cos(t * 1.2)));
    ctx.fillStyle = '#ffd7e3';
    ctx.beginPath();
    ctx.moveTo(-1, 0);
    ctx.bezierCurveTo(-0.4, -0.8, 0.8, -1, 1, -0.3);
    ctx.lineTo(0.68, 0);
    ctx.lineTo(1, 0.2);
    ctx.bezierCurveTo(0.7, 0.95, -0.35, 0.58, -1, 0);
    ctx.fill();
  }

  function draw(timeMs, width, height, scene, intensity, mood) {
    clear();
    if (!ctx || ![timeMs, width, height, intensity].every(Number.isFinite) ||
        width <= 0 || height <= 0 || intensity <= 0 ||
        typeof scene !== 'string' || !Object.hasOwn(counts, scene)) return;
    const t = timeMs / 1000;
    const scale = Math.min(1.25, width / 920, height / 640);
    const density = Math.min(1, Math.sqrt(width * height / 970000));
    const alpha = Math.min(1, intensity) * (mood === 'nap' ? 0.36 : 1);
    const margin = Math.min(width * 0.23, 280);
    const rain = scene === 'rain';
    const falling = rain || scene === 'snow' || scene === 'sakura';
    const speed = rain ? 215 : scene === 'snow' ? 23 : 31;
    const count = Math.ceil(counts[scene] * density);
    for (let i = 0; i < count; i++) {
      const { side, lane, phase, start, depth } = particles[i];
      const wave = t * (0.5 + depth * 0.34) + phase;
      const drift = rain ? 0.006 : 0.052;
      const x = margin * (0.09 + lane * 0.83 + drift * Math.sin(wave));
      const y = falling
        ? fraction(start + t * speed * (0.55 + depth) * scale / height)
        : start * 0.9 + 0.05 + 0.022 * Math.sin(wave);
      const fade = Math.min(1, y * 12, (1 - y) * 12);
      const size = scale * (0.64 + depth * 0.68);
      ctx.save();
      ctx.translate(side === 1 ? x : width - x, y * height);
      ctx.globalAlpha = alpha * fade * (1 - lane * lane) * (0.46 + depth * 0.32);
      if (scene === 'sakura') {
        petal(wave, size * 5.6);
      } else if (rain) {
        ctx.globalAlpha *= 0.55;
        ctx.strokeStyle = '#b8d9ff';
        ctx.lineWidth = size;
        ctx.beginPath();
        ctx.moveTo(0, 0);
        ctx.lineTo(-size * 2, size * 13);
        ctx.stroke();
      } else if (scene === 'snow') {
        dot(1.9 * size, '#f4faff');
      } else {
        ctx.globalAlpha *= 0.57 + Math.sin(wave * 1.55) * 0.4;
        if (scene === 'forest' || scene === 'aurora') {
          const glow = scene === 'forest' ? '#feee9030' : '#79ffda30';
          dot(size * 6, glow);
          dot(size * 3.1, glow);
          dot(size * 1.4, scene === 'forest' ? '#fff8b8' : '#cbfff6');
        } else {
          dot(size * 1.25, '#f3edff');
          if (i % 4 === 0) {
            ctx.fillStyle = '#f6edff88';
            ctx.fillRect(-size * 3, -0.36 * size, 6 * size, 0.72 * size);
            ctx.fillRect(-0.36 * size, -size * 4, 0.72 * size, 8 * size);
          }
        }
      }
      ctx.restore();
    }
  }
  return { draw, clear };
}
export {createSceneMotion}
