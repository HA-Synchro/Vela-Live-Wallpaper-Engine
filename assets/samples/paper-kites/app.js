(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { wind: 0.8, kites: '5', accent: '#FFB74D' };
  var phase = 0;
  var seed = [];

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw(0);
  }

  function drawKite(x, y, size, color, angle, tailPhase) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);

    // tail
    ctx.strokeStyle = 'rgba(246, 242, 234, 0.55)';
    ctx.lineWidth = Math.max(1, size * 0.035);
    ctx.beginPath();
    ctx.moveTo(0, size * 0.72);
    for (var i = 1; i <= 10; i += 1) {
      var t = i / 10;
      ctx.lineTo(Math.sin(tailPhase + t * 5) * size * 0.32 * t, size * 0.72 + size * 1.1 * t);
    }
    ctx.stroke();

    // bow ties on the tail
    ctx.fillStyle = 'rgba(246, 242, 234, 0.5)';
    for (var b = 1; b <= 4; b += 1) {
      var bt = b / 5;
      var bx = Math.sin(tailPhase + bt * 5) * size * 0.32 * bt;
      var by = size * 0.72 + size * 1.1 * bt;
      ctx.beginPath();
      ctx.moveTo(bx, by);
      ctx.lineTo(bx - size * 0.09, by - size * 0.07);
      ctx.lineTo(bx - size * 0.09, by + size * 0.07);
      ctx.closePath();
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(bx, by);
      ctx.lineTo(bx + size * 0.09, by - size * 0.07);
      ctx.lineTo(bx + size * 0.09, by + size * 0.07);
      ctx.closePath();
      ctx.fill();
    }

    // sail: two halves for a folded-paper look
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(0, -size);
    ctx.lineTo(size * 0.62, 0);
    ctx.lineTo(0, size * 0.72);
    ctx.closePath();
    ctx.fill();
    ctx.fillStyle = 'rgba(11, 13, 18, 0.25)';
    ctx.beginPath();
    ctx.moveTo(0, -size);
    ctx.lineTo(-size * 0.62, 0);
    ctx.lineTo(0, size * 0.72);
    ctx.closePath();
    ctx.fill();

    // spine
    ctx.strokeStyle = 'rgba(11, 13, 18, 0.35)';
    ctx.lineWidth = Math.max(1, size * 0.03);
    ctx.beginPath();
    ctx.moveTo(0, -size);
    ctx.lineTo(0, size * 0.72);
    ctx.moveTo(-size * 0.62, 0);
    ctx.lineTo(size * 0.62, 0);
    ctx.stroke();
    ctx.restore();
  }

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    phase += dt * 0.0005 * props.wind;
    var count = parseInt(props.kites, 10) || 5;

    var sky = ctx.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, '#1b1a33');
    sky.addColorStop(0.45, '#4a2a4f');
    sky.addColorStop(0.78, '#9c4a45');
    sky.addColorStop(1, '#e08a4b');
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, h);

    // sun glow on the horizon
    var sun = ctx.createRadialGradient(w * 0.72, h * 0.86, 0, w * 0.72, h * 0.86, h * 0.42);
    sun.addColorStop(0, 'rgba(255, 214, 150, 0.55)');
    sun.addColorStop(1, 'rgba(255, 214, 150, 0)');
    ctx.fillStyle = sun;
    ctx.fillRect(0, h * 0.4, w, h * 0.6);

    // soft clouds
    for (var c = 0; c < 5; c += 1) {
      var cx = ((c * 0.23 + phase * 0.05) % 1.2 - 0.1) * w;
      var cy = h * (0.18 + c * 0.1);
      var cloud = ctx.createRadialGradient(cx, cy, 0, cx, cy, h * 0.16);
      cloud.addColorStop(0, 'rgba(246, 242, 234, 0.08)');
      cloud.addColorStop(1, 'rgba(246, 242, 234, 0)');
      ctx.fillStyle = cloud;
      ctx.fillRect(cx - h * 0.2, cy - h * 0.2, h * 0.4, h * 0.4);
    }

    for (var k = 0; k < count; k += 1) {
      if (!seed[k]) {
        seed[k] = {
          offset: (k * 0.618) % 1,
          depth: 0.45 + ((k * 37) % 55) / 100,
          speed: 0.6 + ((k * 13) % 50) / 100,
          hueShift: k % 3
        };
      }
      var s = seed[k];
      var drift = (phase * 0.045 * s.speed + s.offset) % 1.25;
      var x = (drift - 0.12) * w;
      var y = h * (0.22 + s.depth * 0.36) + Math.sin(phase * 2.2 * s.speed + k * 1.7) * h * 0.045;
      var size = h * (0.045 + s.depth * 0.055);
      var angle = Math.sin(phase * 1.8 * s.speed + k) * 0.22 + 0.35;
      var color = props.accent;
      if (s.hueShift === 1) color = 'rgba(246, 242, 234, 0.85)';
      if (s.hueShift === 2) color = 'rgba(124, 108, 255, 0.9)';
      drawKite(x, y, size, color, angle, phase * 3 * s.speed + k * 2);
    }

    // ground silhouette
    var ground = ctx.createLinearGradient(0, h * 0.86, 0, h);
    ground.addColorStop(0, 'rgba(11, 13, 18, 0)');
    ground.addColorStop(1, 'rgba(11, 13, 18, 0.92)');
    ctx.fillStyle = ground;
    ctx.fillRect(0, h * 0.84, w, h * 0.16);
  }

  var last = 0;
  var running = true;
  function frame(ts) {
    if (!running) return;
    var dt = last ? Math.min(50, ts - last) : 16;
    last = ts;
    draw(dt);
    window.requestAnimationFrame(frame);
  }

  Vela.on('properties', function (values) {
    props = { wind: values.wind, kites: values.kites, accent: values.accent };
    draw(0);
  });
  Vela.on('state', function (state) {
    if (state === 'paused') running = false;
    else if (!running) {
      running = true;
      last = 0;
      window.requestAnimationFrame(frame);
    }
  });
  window.addEventListener('resize', resize);
  resize();
  if (!Vela.env.reducedMotion) window.requestAnimationFrame(frame);
  Vela.ready();
})();
