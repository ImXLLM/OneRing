package com.mairon.code;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

/** Lazy singleton holder for the Engine (survives activity recreation). */
public final class EngineHolder {
    private static volatile Engine instance;

    private EngineHolder() {}

    public static Engine get(Context ctx) {
        if (instance == null) {
            synchronized (EngineHolder.class) {
                if (instance == null) instance = new Engine(ctx.getApplicationContext());
            }
        }
        return instance;
    }
}
