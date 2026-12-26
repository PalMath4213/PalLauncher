package org.pallauncher.app;

import android.Manifest;
import android.app.NativeActivity;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.provider.Settings;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.TimeUnit;

/** Quello che solo Android sa fare. Il resto del launcher è in Rust e chiama questi metodi da altri thread. */
public class Attivita extends NativeActivity {
    static volatile Attivita aperta;
    private volatile boolean davanti, avvisata;

    @Override protected void onCreate(Bundle b) {
        aperta = this;
        avvisata = b == null && getIntent().hasExtra("avviso");
        super.onCreate(b);
    }

    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        avvisata |= i.hasExtra("avviso");
    }

    /** Vero una volta sola, se la persona è arrivata toccando una notifica. */
    public boolean avvisata() {
        boolean a = avvisata;
        avvisata = false;
        return a;
    }

    @Override protected void onResume() {
        super.onResume();
        davanti = true;
    }

    @Override protected void onPause() {
        davanti = false;
        super.onPause();
    }

    @Override protected void onDestroy() {
        if (aperta == this) aperta = null;
        super.onDestroy();
    }

    static String versioneDi(Context c, String pacchetto) {
        try {
            String v = c.getPackageManager().getPackageInfo(pacchetto, 0).versionName;
            return v == null ? "0" : v;
        } catch (PackageManager.NameNotFoundException e) {
            return "";
        }
    }

    /** Vuota se l'app non c'è. */
    public String versione(String pacchetto) { return versioneDi(this, pacchetto); }

    public boolean apri(String pacchetto) {
        Intent i = getPackageManager().getLaunchIntentForPackage(pacchetto);
        return i != null && parti(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    public boolean web(String indirizzo) {
        return parti(new Intent(Intent.ACTION_VIEW, Uri.parse(indirizzo)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    private boolean parti(Intent i) {
        try {
            startActivity(i);
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** La prima volta: porta all'impostazione di Android e aspetta che la persona torni. */
    private boolean permesso() throws InterruptedException {
        if (getPackageManager().canRequestPackageInstalls()) return true;
        if (!parti(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName())))) return false;
        long inizio = SystemClock.elapsedRealtime();
        while (davanti && SystemClock.elapsedRealtime() - inizio < 5000) Thread.sleep(100);
        while (!davanti && SystemClock.elapsedRealtime() - inizio < 600000) Thread.sleep(200);
        return getPackageManager().canRequestPackageInstalls();
    }

    /** Aspetta la risposta della persona. Vuota se è andata bene. */
    public String installa(String file, String pacchetto) {
        PackageInstaller p = getPackageManager().getPackageInstaller();
        int id = -1;
        try {
            if (!permesso()) return "Android vuole il tuo permesso: attiva «Consenti da questa fonte» e riprova.";
            PackageInstaller.SessionParams s = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            s.setAppPackageName(pacchetto); // un apk con un altro nome viene rifiutato
            if (Build.VERSION.SDK_INT >= 31) s.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
            id = p.createSession(s);
            File f = new File(file);
            try (PackageInstaller.Session sessione = p.openSession(id)) {
                try (InputStream da = new FileInputStream(f); OutputStream a = sessione.openWrite("app", 0, f.length())) {
                    byte[] pezzo = new byte[1 << 16];
                    for (int n; (n = da.read(pezzo)) > 0; ) a.write(pezzo, 0, n);
                    sessione.fsync(a);
                }
                Esito.svuota();
                sessione.commit(risposta());
            }
            return Esito.aspetta();
        } catch (Exception e) {
            if (id >= 0) try { p.abandonSession(id); } catch (RuntimeException x) { /* già chiusa */ }
            return "Android non riesce a installarla: " + e.getMessage();
        }
    }

    public String togli(String pacchetto) {
        try {
            Esito.svuota();
            getPackageManager().getPackageInstaller().uninstall(pacchetto, risposta());
            return Esito.aspetta();
        } catch (Exception e) {
            return "Android non riesce a toglierla: " + e.getMessage();
        }
    }

    private android.content.IntentSender risposta() {
        int f = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        return PendingIntent.getBroadcast(this, 1, new Intent(this, Esito.class), f).getIntentSender();
    }

    /** Le app da tenere d'occhio anche a launcher chiuso. */
    public void controlla(String elenco, boolean chiedi) {
        getSharedPreferences("controllo", 0).edit().putString("elenco", elenco).apply();
        JobScheduler j = getSystemService(JobScheduler.class);
        if (j.getPendingJob(1) == null) {
            j.schedule(new JobInfo.Builder(1, new ComponentName(this, Controllo.class)).setPeriodic(TimeUnit.HOURS.toMillis(12))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPersisted(true).build());
        }
        // si chiede solo a chi ha almeno un'app da tenere aggiornata
        if (chiedi && Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            runOnUiThread(() -> requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1));
        }
    }
}
