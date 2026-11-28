package dev.dioxus.main

import android.content.Context

// Variante F-Droid: sin auto-actualización ni WorkManager.
class UpdateCheckWorker {
    companion object {
        fun schedule(context: Context) {}
    }
}
