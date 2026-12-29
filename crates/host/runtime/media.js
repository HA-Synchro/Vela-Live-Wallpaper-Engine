// Built-in media player page. Used for video, GIF, animated WebP and images.
// Reads its source and playback settings from the query string and reports
// readiness and load errors back to the host.
(function () {
  'use strict';

  var params = new URLSearchParams(window.location.search);
  var kind = params.get('kind') || 'image';
  var filePath = params.get('path') || '';
  var fit = params.get('fit') || 'cover';
  var looped = params.get('loop') !== '0';
  var muted = params.get('muted') !== '0';
  var volume = Number(params.get('volume') || '1');
  var isVideo = kind === 'video';

  var video = document.getElementById('video');
  var image = document.getElementById('image');

  function post(message) {
    try {
      if (window.chrome && window.chrome.webview) {
        window.chrome.webview.postMessage(JSON.stringify(message));
      }
    } catch (error) {
      // Host is gone.
    }
  }

  function applyFit() {
    var mode = fit === 'contain' ? 'contain' : fit === 'stretch' ? 'fill' : 'cover';
    video.style.objectFit = mode;
    image.style.objectFit = mode;
  }

  function applyAudio() {
    if (!isVideo) return;
    video.loop = looped;
    video.muted = muted || !(volume > 0);
    try {
      video.volume = Math.max(0, Math.min(1, volume));
    } catch (error) {
      // Volume is read-only until the first frame in some builds.
    }
  }

  function reportReady() {
    post({ type: 'vela-ready', title: document.title || '' });
  }

  function reportError(code, message, retryable) {
    post({ type: 'vela-error', code: code, message: message, retryable: !!retryable });
  }

  applyFit();
  applyAudio();

  var source = '/asset?path=' + encodeURIComponent(filePath);

  if (isVideo) {
    video.style.display = 'block';
    video.preload = 'auto';
    video.addEventListener(
      'loadeddata',
      function () {
        var playAttempt = video.play();
        if (playAttempt && typeof playAttempt.catch === 'function') playAttempt.catch(function () {});
        reportReady();
      },
      { once: true }
    );
    video.addEventListener(
      'error',
      function () {
        reportError('UNSUPPORTED_CODEC', 'This video could not be played.', true);
      },
      { once: true }
    );
    video.src = source;
  } else {
    image.style.display = 'block';
    image.addEventListener('load', reportReady, { once: true });
    image.addEventListener(
      'error',
      function () {
        reportError('FILE_UNREADABLE', 'The image file could not be read.', true);
      },
      { once: true }
    );
    image.src = source;
  }

  window.__velaMedia = {
    pause: function () {
      if (isVideo) {
        try {
          video.pause();
        } catch (error) {
          // ignore
        }
      }
    },
    resume: function () {
      if (isVideo) {
        var attempt = video.play();
        if (attempt && typeof attempt.catch === 'function') attempt.catch(function () {});
      }
    },
    configure: function (config) {
      if (!config) return;
      if (typeof config.fit === 'string') {
        fit = config.fit;
        applyFit();
      }
      if (typeof config.looped === 'boolean') looped = config.looped;
      if (typeof config.muted === 'boolean') muted = config.muted;
      if (typeof config.volume === 'number' && isFinite(config.volume)) volume = config.volume;
      applyAudio();
    }
  };
})();
