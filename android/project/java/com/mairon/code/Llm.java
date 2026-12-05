package com.mairon.code;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * MAIRON Code — LLM cascade (port of llm.js, keyless lanes).
 * Streams SSE chat completions; tries lanes in order until one produces content.
 */
public final class Llm {
    private Llm() {}

    public static class Lane {
        public final String name, url, model, apiKey;
        public Lane(String name, String url, String model, String apiKey) {
            this.name = name; this.url = url; this.model = model; this.apiKey = apiKey;
        }
    }

    public static class CompleteResult { public final String text, lane;
        public CompleteResult(String text, String lane) { this.text = text; this.lane = lane; }
    }

    public static class LaneException extends Exception { public LaneException(String m) { super(m); } }

    private static Lane kilo(String model) {
        return new Lane(model.substring(model.lastIndexOf('/') + 1),
                "https://api.kilo.ai/api/gateway/v1/chat/completions", model, null);
    }

    private static Lane ovh(String model) {
        return new Lane(model,
                "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1/chat/completions", model, null);
    }

    public static Lane laneById(String id) {
        if ("ernie-flash".equals(id)) return kilo("baidu/ernie-5.5-flash-preview:free");
        if ("nemotron-super".equals(id)) return kilo("nvidia/nemotron-3.5-super-vl:free");
        if ("nemotron-ultra".equals(id)) return kilo("nvidia/nemotron-3-ultra-550b-a55b:free");
        if ("gpt-oss-120b".equals(id)) return ovh("gpt-oss-120b");
        if ("qwen-ovh".equals(id)) return ovh("Qwen3.8-27B");
        return null;
    }

    // UI model ids (MAIRON shell picker) -> preferred lane
    private static String preferredLane(String modelId) {
        if (modelId == null) return null;
        switch (modelId) {
            case "0x-alpha": return "ernie-flash";
            case "0x-kia": return "nemotron-super";
            case "0x-mairon": return "gpt-oss-120b";
            default:
                return laneById(modelId) != null ? modelId : null;
        }
    }

    public static List<Lane> buildLanes(List<String> order, JSONObject provider, String preferredModel) {
        List<Lane> lanes = new ArrayList<>();
        if (provider != null) {
            String bu = provider.optString("base_url", "").trim();
            String ak = provider.optString("api_key", "").trim();
            String mo = provider.optString("model", "").trim();
            if (!bu.isEmpty() && !ak.isEmpty() && !mo.isEmpty()) {
                while (bu.endsWith("/")) bu = bu.substring(0, bu.length() - 1);
                lanes.add(new Lane("custom-provider", bu, mo, ak));
            }
        }
        List<String> ids = new ArrayList<>();
        if (order != null) ids.addAll(order);
        String pref = preferredLane(preferredModel);
        if (pref != null) {
            ids.remove(pref);
            ids.add(0, pref);
        }
        for (String id : ids) {
            Lane l = laneById(id);
            if (l != null) lanes.add(l);
        }
        return lanes;
    }

    public static String extractDelta(String line) {
        try {
            JSONObject parsed = new JSONObject(line);
            JSONArray choices = parsed.optJSONArray("choices");
            if (choices == null || choices.length() == 0) return null;
            JSONObject choice = choices.optJSONObject(0);
            if (choice == null) return null;
            JSONObject d = choice.optJSONObject("delta");
            if (d == null) d = choice.optJSONObject("message");
            if (d == null) return null;
            String content = d.optString("content", "");
            if (content.isEmpty()) return null;
            return content;
        } catch (Exception e) { return null; }
    }

    private static String shortErr(Throwable e) {
        String s = String.valueOf(e == null ? "" : (e.getMessage() == null ? e.toString() : e.getMessage()));
        return s.length() > 120 ? s.substring(0, 120) : s;
    }

    // ------------------------------------------------------------------ one lane, streamed

    /** One request to one lane, streamed. Returns full text or throws LaneException / AbortedException. */
    public static String callLane(Lane lane, String system, JSONArray history, int maxTokens,
                                  DeltaSink onDelta, AtomicBoolean abort) throws Exception {
        JSONArray msgs = new JSONArray();
        msgs.put(new JSONObject().put("role", "system").put("content", system));
        for (int i = 0; i < history.length(); i++) {
            JSONObject m = history.optJSONObject(i);
            if (m != null) {
                msgs.put(new JSONObject().put("role", m.optString("role"))
                        .put("content", m.optString("content")));
            }
        }
        JSONObject body = new JSONObject();
        body.put("model", lane.model);
        body.put("stream", true);
        body.put("max_tokens", maxTokens);
        body.put("temperature", 0.2);
        body.put("messages", msgs);
        byte[] bodyBytes = body.toString().getBytes(StandardCharsets.UTF_8);

        HttpURLConnection conn = null;
        long started = System.currentTimeMillis();
        try {
            conn = (HttpURLConnection) new URL(lane.url).openConnection();
            conn.setConnectTimeout(30000);
            conn.setReadTimeout(120000);
            conn.setRequestMethod("POST");
            conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type", "application/json");
            conn.setRequestProperty("Accept", "text/event-stream");
            conn.setRequestProperty("User-Agent", "MAIRON-Android/0.2.0");
            if (lane.apiKey != null && !lane.apiKey.isEmpty()) {
                conn.setRequestProperty("Authorization", "Bearer " + lane.apiKey);
            }
            OutputStream out = conn.getOutputStream();
            out.write(bodyBytes);
            out.flush();
            out.close();

            int status = conn.getResponseCode();
            if (status < 200 || status >= 300) {
                String txt = "";
                try {
                    InputStream es = conn.getErrorStream();
                    if (es != null) {
                        txt = MaironConfig.readAll(es);
                        if (txt.length() > 160) txt = txt.substring(0, 160);
                    }
                } catch (Exception ignored) {}
                throw new LaneException(lane.name + ": HTTP " + status + " " + txt);
            }

            String ct = conn.getContentType() == null ? "" : conn.getContentType();
            StringBuilder full = new StringBuilder();

            if (ct.contains("text/event-stream")) {
                BufferedReader br = new BufferedReader(
                        new InputStreamReader(conn.getInputStream(), StandardCharsets.UTF_8), 8192);
                String line;
                while ((line = br.readLine()) != null) {
                    if (abort != null && abort.get()) throw new Tools.AbortedException();
                    if (System.currentTimeMillis() - started > 180000) break; // 180s overall cap
                    String l = line.trim();
                    if (!l.startsWith("data:")) continue;
                    String data = l.substring(5).trim();
                    if (data.isEmpty() || "[DONE]".equals(data)) continue;
                    String delta = extractDelta(data);
                    if (delta != null) {
                        onDelta.delta(delta);
                        full.append(delta);
                    }
                }
                try { br.close(); } catch (Exception ignored) {}
            } else {
                String txt = MaironConfig.readAll(conn.getInputStream());
                JSONObject v;
                try { v = new JSONObject(txt); }
                catch (Exception e) { throw new LaneException(lane.name + ": non-JSON body"); }
                JSONArray choices = v.optJSONArray("choices");
                String c = null;
                if (choices != null && choices.length() > 0) {
                    JSONObject ch = choices.optJSONObject(0);
                    if (ch != null) {
                        JSONObject msg = ch.optJSONObject("message");
                        if (msg != null) c = msg.optString("content", null);
                    }
                }
                if (c != null && !c.isEmpty()) { onDelta.delta(c); full.append(c); }
            }

            if (full.toString().trim().isEmpty()) throw new LaneException(lane.name + ": empty response");
            return full.toString();
        } catch (Tools.AbortedException e) {
            throw e;
        } catch (LaneException e) {
            throw e;
        } catch (Exception e) {
            if (abort != null && abort.get()) throw new Tools.AbortedException();
            throw new LaneException(lane.name + ": " + shortErr(e));
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    public interface DeltaSink { void delta(String text); }

    /** Try lanes in order until one produces content. */
    public static CompleteResult complete(List<Lane> lanes, String system, JSONArray history, int maxTokens,
                                          DeltaSink onDelta, LaneError onLaneError, AtomicBoolean abort) throws Exception {
        List<String> errors = new ArrayList<>();
        for (Lane lane : lanes) {
            try {
                String text = callLane(lane, system, history, maxTokens, onDelta, abort);
                return new CompleteResult(text, lane.name);
            } catch (Tools.AbortedException e) {
                throw e;
            } catch (Exception e) {
                String msg = lane.name + ": " + shortErr(e);
                errors.add(msg);
                if (onLaneError != null) onLaneError.error(msg);
            }
        }
        StringBuilder all = new StringBuilder();
        for (int i = 0; i < errors.size(); i++) {
            if (i > 0) all.append('\n');
            all.append(errors.get(i));
        }
        String joined = all.toString();
        throw new Exception("همه مسیرهای مدل شکست خوردند:\n" +
                (joined.length() > 800 ? joined.substring(0, 800) : joined));
    }

    public interface LaneError { void error(String message); }
}
