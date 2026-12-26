package org.pallauncher.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobParameters;
import android.app.job.JobService;
import android.content.Intent;
import android.content.SharedPreferences;
import android.util.Log;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.Scanner;
import org.json.JSONArray;
import org.json.JSONObject;

/** Ogni tanto guarda se è uscita una versione nuova delle app installate e avvisa, una volta per versione. */
public class Controllo extends JobService {
    @Override public boolean onStartJob(JobParameters p) {
        new Thread(() -> {
            try {
                controlla();
            } catch (Exception e) {
                Log.w("PalLauncher", "controllo degli aggiornamenti", e);
            }
            jobFinished(p, false);
        }).start();
        return true;
    }

    @Override public boolean onStopJob(JobParameters p) { return false; }

    private void controlla() throws Exception {
        SharedPreferences s = getSharedPreferences("controllo", 0);
        JSONArray elenco = new JSONArray(s.getString("elenco", "[]"));
        for (int n = 0; n < elenco.length(); n++) {
            JSONObject app = elenco.getJSONObject(n);
            String pacchetto = app.getString("pacchetto"), mia = Attivita.versioneDi(this, pacchetto);
            if (mia.isEmpty()) continue;
            String nuova = ultima(app.getString("indirizzo"));
            if (nuova.isEmpty() || !piuNuova(nuova, mia) || nuova.equals(s.getString("detta " + pacchetto, ""))) continue;
            avvisa(pacchetto, app.getString("nome"), nuova);
            s.edit().putString("detta " + pacchetto, nuova).apply();
        }
    }

    private static String ultima(String indirizzo) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(indirizzo).openConnection();
        c.setConnectTimeout(10000);
        c.setReadTimeout(20000);
        c.setRequestProperty("User-Agent", "PalLauncher");
        try {
            if (c.getResponseCode() != 200) return "";
            try (InputStream i = c.getInputStream(); Scanner t = new Scanner(i, "UTF-8").useDelimiter("\\A")) {
                JSONArray uscite = new JSONArray(t.hasNext() ? t.next() : "[]");
                for (int n = 0; n < uscite.length(); n++) {
                    JSONObject u = uscite.getJSONObject(n);
                    if (!u.optBoolean("draft") && !u.optBoolean("prerelease")) return u.getString("tag_name").replaceFirst("^v", "");
                }
            }
            return "";
        } finally {
            c.disconnect();
        }
    }

    static boolean piuNuova(String a, String b) {
        String[] x = a.split("\\D+"), y = b.split("\\D+");
        for (int n = 0; n < Math.max(x.length, y.length); n++) {
            long p = n < x.length && !x[n].isEmpty() ? Long.parseLong(x[n]) : 0, q = n < y.length && !y[n].isEmpty() ? Long.parseLong(y[n]) : 0;
            if (p != q) return p > q;
        }
        return false;
    }

    private void avvisa(String pacchetto, String nome, String versione) {
        NotificationManager m = getSystemService(NotificationManager.class);
        m.createNotificationChannel(new NotificationChannel("aggiornamenti", getString(R.string.canale), NotificationManager.IMPORTANCE_DEFAULT));
        PendingIntent apri = PendingIntent.getActivity(this, 0, new Intent(this, Attivita.class).putExtra("avviso", true), PendingIntent.FLAG_IMMUTABLE);
        m.notify(pacchetto, 1, new Notification.Builder(this, "aggiornamenti").setSmallIcon(R.drawable.avviso).setColor(0xff246fff)
            .setContentTitle(getString(R.string.titolo, nome)).setContentText(getString(R.string.testo, versione))
            .setContentIntent(apri).setAutoCancel(true).build());
    }
}
