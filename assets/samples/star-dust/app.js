(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { drift: 0.5, count: 140, tint: '#CFE0FF' };
  var stars = [];
  var time = 0;

  function hexToRgb(hex) {
    var value = parseInt((hex || '#CFE0FF').slice(1), 16);
    return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
  }

  function makeStars() {
    stars = [];
    var total = Math.max(10, Math.round(props.count));
    for (var i = 0; i < total; i += 1) {
      stars.push({
        x: Math.random(),
        y: Math.random(),
        depth: 0.25 + Math.random() * 0.75,
        size: 0.5 + Math.random() * 1.9,
        twinkle: Math.random() * Math.PI * 2,
        speed: 0.4 + Math.random() * 0.9
      });
    }
  }

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw(0);
  }

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    var tint = hexToRgb(props.tint);
    time += dt * 0.001 * (0.3 + props.drift);

    var bg = ctx.createLinearGradient(0, 0, w, h);
    bg.addColorStop(0, '#05070f');
    bg.addColorStop(0.55, '#0b1024');
    bg.addColorStop(1, '#0a1420');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // nebula wash
    var nebulaA = ctx.createRadialGradient(w * 0.25, h * 0.3, 0, w * 0.25, h * 0.3, Math.max(w, h) * 0.45);
    nebulaA.addColorStop(0, 'rgba(124, 108, 255, 0.16)');
    nebulaA.addColorStop(1, 'rgba(124, 108, 255, 0)');
    ctx.fillStyle = nebulaA;
    ctx.fillRect(0, 0, w, h);
    var nebulaB = ctx.createRadialGradient(w * 0.8, h * 0.72, 0, w * 0.8, h * 0.72, Math.max(w, h) * 0.4);
    nebulaB.addColorStop(0, 'rgba(85, 214, 194, 0.12)');
    nebulaB.addColorStop(1, 'rgba(85, 214, 194, 0)');
    ctx.fillStyle = nebulaB;
    ctx.fillRect(0, 0, w, h);

    for (var i = 0; i < stars.length; i += 1) {
      var star = stars[i];
      var x = ((star.x + time * 0.015 * star.speed * star.depth) % 1) * w;
      var y = ((star.y + Math.sin(time * 0.15 + star.twinkle) * 0.01) % 1) * h;
      var pulse = 0.55 + 0.45 * Math.sin(time * 2 * star.speed + star.twinkle);
      var alpha = (0.35 + 0.6 * pulse) * star.depth;
      ctx.fillStyle = 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',' + alpha.toFixed(3) + ')';
      if (star.size > 1.8) {
        ctx.shadowColor = props.tint;
        ctx.shadowBlur = 10;
      }
      ctx.beginPath();
      ctx.arc(x, y, star.size * (0.8 + star.depth * 0.5), 0, Math.PI * 2);
      ctx.fill();
      ctx.shadowBlur = 0;
    }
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
    var previousCount = props.count;
    props = { drift: values.drift, count: values.count, tint: values.tint };
    if (previousCount !== props.count) makeStars();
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
  makeStars();
  resize();
  if (!Vela.env.reducedMotion) window.requestAnimationFrame(frame);
  Vela.ready();
})();
