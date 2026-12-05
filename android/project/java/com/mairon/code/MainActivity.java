package com.mairon.code;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

/** MAIRON Code — main activity: hosts the renderer (WebView) + the engine bridge. */
public class MainActivity extends Activity {
    // Virtual origin the React bundle is served from (intercepted, never hits the network).
    private static final String UI_HOST = "mairon.local";
    private static final Map<String, String> MIME;
    static {
        MIME = new HashMap<>();
        MIME.put("html", "text/html");
        MIME.put("js", "text/javascript");
        MIME.put("mjs", "text/javascript");
        MIME.put("css", "text/css");
        MIME.put("json", "application/json");
        MIME.put("txt", "text/plain");
        MIME.put("png", "image/png");
        MIME.put("jpg", "image/jpeg");
        MIME.put("jpeg", "image/jpeg");
        MIME.put("svg", "image/svg+xml");
        MIME.put("ico", "image/x-icon");
        MIME.put("woff", "font/woff");
        MIME.put("woff2", "font/woff2");
        MIME.put("webmanifest", "application/manifest+json");
    }

    private WebView web;
    private UISink sink;
    private Bridge bridge;
    private Engine engine;
    private final Handler ui = new Handler(Looper.getMainLooper());

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        getWindow().setStatusBarColor(Color.parseColor("#0b0b10"));
        if (Build.VERSION.SDK_INT >= 28) {
            getWindow().setNavigationBarColor(Color.parseColor("#0b0b10"));
        }

        engine = EngineHolder.get(this);
        sink = new UISink();
        bridge = new Bridge(this, engine, sink);

        web = new WebView(this);
        web.setBackgroundColor(Color.parseColor("#0b0b10"));
        WebSettings st = web.getSettings();
        st.setJavaScriptEnabled(true);
        st.setDomStorageEnabled(true);
        st.setAllowFileAccess(true);
        st.setAllowContentAccess(false);
        st.setLoadWithOverviewMode(true);
        st.setUseWideViewPort(true);
        st.setMediaPlaybackRequiresUserGesture(false);

        web.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri u = request.getUrl();
                if (u != null && UI_HOST.equals(u.getHost())) {
                    return serveAsset(u.getPath() == null ? "/index.html" : u.getPath());
                }
                return null;
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri u = request.getUrl();
                String scheme = u.getScheme() == null ? "" : u.getScheme();
                if (UI_HOST.equals(u.getHost())) return false;
                if ("file".equals(scheme)) return false;
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, u));
                } catch (Exception ignored) {}
                return true;
            }
        });

        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onJsAlert(WebView view, String url, String message, JsResult result) {
                new AlertDialog.Builder(MainActivity.this)
                        .setMessage(message)
                        .setPositiveButton("باشه", (d, w) -> result.confirm())
                        .setOnCancelListener(d -> result.cancel())
                        .show();
                return true;
            }

            @Override
            public boolean onJsConfirm(WebView view, String url, String message, JsResult result) {
                new AlertDialog.Builder(MainActivity.this)
                        .setMessage(message)
                        .setPositiveButton("بله", (d, w) -> result.confirm())
                        .setNegativeButton("خیر", (d, w) -> result.cancel())
                        .setOnCancelListener(d -> result.cancel())
                        .show();
                return true;
            }

            @Override
            public boolean onJsPrompt(WebView view, String url, String message, String defaultValue,
                                      JsPromptResult result) {
                FrameLayout box = new FrameLayout(MainActivity.this);
                final EditText input = new EditText(MainActivity.this);
                input.setText(defaultValue == null ? "" : defaultValue);
                input.setSelection(input.getText().length());
                FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                lp.setMargins(dp(20), dp(6), dp(20), dp(6));
                input.setLayoutParams(lp);
                box.addView(input);
                new AlertDialog.Builder(MainActivity.this)
                        .setTitle(message)
                        .setView(box)
                        .setPositiveButton("تأیید", (d, w) -> result.confirm(input.getText().toString()))
                        .setNegativeButton("بی‌خیال", (d, w) -> result.cancel())
                        .setOnCancelListener(d -> result.cancel())
                        .show();
                return true;
            }
        });

        setContentView(web);
        sink.attach(web, ui);
        engine.setSink(sink);
        web.addJavascriptInterface(bridge, "MaironBridge");
        web.loadUrl("https://" + UI_HOST + "/index.html");

        KeepService.start(this);
        requestNotifications();
    }

    private void requestNotifications() {
        if (Build.VERSION.SDK_INT >= 33 &&
                checkSelfPermission("android.permission.POST_NOTIFICATIONS") != 0) {
            try {
                requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 7);
            } catch (Exception ignored) {}
        }
    }

    /** Serves the Next.js static export from assets/www over the virtual UI origin. */
    private WebResourceResponse serveAsset(String path) {
        String clean = path == null ? "/index.html" : path;
        while (clean.startsWith("//")) clean = clean.substring(1);
        if (clean.isEmpty() || clean.equals("/")) clean = "/index.html";
        String rel = "www" + clean;
        InputStream is = null;
        try {
            try {
                is = getAssets().open(rel);
            } catch (IOException notFound) {
                is = getAssets().open("www/index.html");
            }
            ByteArrayOutputStream buf = new ByteArrayOutputStream();
            byte[] chunk = new byte[8192];
            int n;
            while ((n = is.read(chunk)) > 0) buf.write(chunk, 0, n);
            is.close();
            String ext = "";
            int dot = clean.lastIndexOf('.');
            if (dot >= 0) ext = clean.substring(dot + 1).toLowerCase();
            String mime = MIME.getOrDefault(ext, "application/octet-stream");
            Map<String, String> headers = new HashMap<>();
            headers.put("Access-Control-Allow-Origin", "*");
            return new WebResourceResponse(mime, "utf-8", 200, "OK", headers,
                    new java.io.ByteArrayInputStream(buf.toByteArray()));
        } catch (IOException e) {
            return new WebResourceResponse("text/plain", "utf-8",
                    new java.io.ByteArrayInputStream("asset missing".getBytes()));
        } finally {
            try { if (is != null) is.close(); } catch (Exception ignored) {}
        }
    }

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BACK) {
            moveTaskToBack(true);
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    @Override
    protected void onDestroy() {
        if (sink != null) sink.detach();
        super.onDestroy();
    }

    /** Event sink: batches delta events, forwards everything to the WebView on the UI thread. */
    class UISink implements Engine.Sink {
        private volatile WebView target;
        private Handler handler;
        private final Object lock = new Object();
        private final StringBuilder pending = new StringBuilder();
        private long lastFlush = 0;

        void attach(WebView w, Handler h) { this.target = w; this.handler = h; }

        void detach() { this.target = null; }

        @Override
        public void emit(JSONObject ev) {
            String type = ev.optString("type", "");
            if ("delta".equals(type)) {
                synchronized (lock) {
                    pending.append(ev.optString("text", ""));
                    long now = System.currentTimeMillis();
                    if (pending.length() > 900 || now - lastFlush > 90) flushLocked();
                }
                return;
            }
            synchronized (lock) { flushLocked(); }
            dispatch(ev.toString());
        }

        private void flushLocked() {
            if (pending.length() == 0) return;
            String text = pending.toString();
            pending.setLength(0);
            lastFlush = System.currentTimeMillis();
            try {
                dispatch(new JSONObject().put("type", "delta").put("text", text).toString());
            } catch (Exception ignored) {}
        }

        private void dispatch(String json) {
            Handler h = handler;
            WebView w = target;
            if (h == null || w == null) return;
            final String encoded = JSONObject.quote(json);
            h.post(() -> {
                try {
                    w.evaluateJavascript("window.__maironEvent && window.__maironEvent(" + encoded + ");", null);
                } catch (Exception ignored) {}
            });
        }

        void flushNow() { synchronized (lock) { flushLocked(); } }
    }
}
