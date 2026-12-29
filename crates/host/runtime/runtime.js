// Vela pack runtime. The host injects this file into every web pack surface
// before any pack script runs. It is the ONLY bridge a pack gets:
// read properties and environment, subscribe to state, and call ready().
// It cannot call Tauri, read files, open windows or start processes.
(function () {
  'use strict';

  var listeners = { properties: [], state: [] };
  var frameInterval = 1000 / 30;
  var lastFrame = 0;

  // Environment object. Vela.env is the same object; the host updates fpsCap.
  var env = {
    width: window.innerWidth,
    height: window.innerHeight,
    dpr: window.devicePixelRatio || 1,
    fpsCap: 30,
    reducedMotion: !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches)
  };

  // Cap the animation loop. requestAnimationFrame calls are spaced to the
  // chosen FPS cap. A hidden or paused surface already stops getting frames
  // from WebView2.
  var rawRaf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = function (callback) {
    return rawRaf(function (timestamp) {
      var wait = frameInterval - (timestamp - lastFrame);
      if (wait > 1.5) {
        window.setTimeout(function () { rawRaf(callback); }, wait);
      } else {
        lastFrame = timestamp;
        callback(timestamp);
      }
    });
  };

  function post(message) {
    try {
      if (window.chrome && window.chrome.webview) {
        window.chrome.webview.postMessage(JSON.stringify(message));
      }
    } catch (error) {
      // Nothing to do: the host is gone.
    }
  }

  function emit(name, payload) {
    var list = listeners[name] || [];
    for (var i = 0; i < list.length; i += 1) {
      try {
        list[i](payload);
      } catch (error) {
        // A failing listener must not stop the others.
      }
    }
  }

  // Frozen read-only API handed to the pack.
  var api = {
    env: env,
    on: function (name, callback) {
      if (listeners[name] && typeof callback === 'function') {
        listeners[name].push(callback);
      }
    },
    ready: function () {
      post({ type: 'vela-ready', title: document.title || '' });
    }
  };

  Object.defineProperty(window, 'Vela', {
    value: Object.freeze(api),
    writable: false,
    configurable: false,
    enumerable: true
  });

  // Host-side control. Not reachable through Vela; only the host sends state.
  window.__velaHost = {
    apply: function (config) {
      if (!config) return;
      if (typeof config.fpsCap === 'number' && config.fpsCap > 0) {
        env.fpsCap = config.fpsCap;
        frameInterval = 1000 / config.fpsCap;
      }
      if (config.properties) {
        emit('properties', config.properties);
      }
    },
    setState: function (state) {
      if (state === 'paused') emit('state', 'paused');
      else if (state === 'resized') emit('state', 'resized');
      else emit('state', 'playing');
    },
    resize: function () {
      env.width = window.innerWidth;
      env.height = window.innerHeight;
      emit('state', 'resized');
    }
  };

  window.addEventListener('resize', function () {
    window.__velaHost.resize();
  });
})();
