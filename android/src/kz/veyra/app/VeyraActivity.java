package kz.veyra.app;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;
import android.view.ViewGroup;
import android.widget.FrameLayout;

import org.json.JSONObject;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;

/** Activity wrapper: original Rust game is still rendered by NativeActivity.
 * Updates are optional, verified, and installed by Android's own installer. */
public final class VeyraActivity extends NativeActivity {
    private static final int INSTALL_PERMISSION = 809;
    private static final long AUTO_INTERVAL = 6L * 60 * 60 * 1000;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final AtomicBoolean busy = new AtomicBoolean(false);
    private volatile boolean resumed, destroyed;
    private volatile AtomicBoolean cancellation;
    private AlertDialog dialog;
    private CinematicLoading loading;
    private boolean startupPresented;
    private UpdatePolicy ready;
    private boolean permissionPending;
    private final Runnable automatic = () -> {
        if (alive() && getPackageName().equals(UpdatePolicy.PACKAGE)) {
            long last=getPreferences(0).getLong("lastSuccessfulUpdateCheck",0L);
            long now=System.currentTimeMillis();
            if (now<last || now-last>=AUTO_INTERVAL) check(false);
        }
    };

    @Override protected void onCreate(Bundle state) { super.onCreate(state); }
    @Override protected void onResume() {
        super.onResume();resumed=true;
        if(loading!=null)loading.setActive(true);
        ui.removeCallbacks(automatic);ui.postDelayed(automatic,3500L);
    }
    @Override protected void onPause(){resumed=false;if(loading!=null)loading.setActive(false);ui.removeCallbacks(automatic);super.onPause();}
    @Override protected void onDestroy(){
        destroyed=true;ui.removeCallbacksAndMessages(null);dismissLoading();
        AtomicBoolean c=cancellation;if(c!=null)c.set(true);
        worker.shutdownNow();closeDialog();super.onDestroy();
    }
    /** Native worker stage. No timer can dismiss the loading overlay:
     * READY is sent only after the Vulkan present / GLES swap succeeded.
     * The overlay is installed only after JNI actually reports startup,
     * so an unavailable bridge cannot leave opaque UI covering the game. */
    public void onNativeLoadingStage(int stage){
        runOnUiThread(()->{
            if(destroyed||startupPresented)return;
            if(stage==5){startupPresented=true;dismissLoading();return;}
            if(stage<1||stage>4)return;
            if(loading==null){
                loading=new CinematicLoading(this);
                getWindow().addContentView(loading,new FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,ViewGroup.LayoutParams.MATCH_PARENT));
                loading.setActive(resumed);
            }
            loading.setStage(stage);
        });
    }
    private void dismissLoading(){
        CinematicLoading old=loading;loading=null;
        if(old==null)return;
        old.close();
        if(old.getParent() instanceof ViewGroup)((ViewGroup)old.getParent()).removeView(old);
    }
    private boolean alive(){return resumed&&!destroyed&&!isFinishing();}
    /** Called by the Rust render worker; Android UI only runs on main thread. */
    public void onNativeCheckUpdates(){runOnUiThread(()->check(true));}
    private void toast(String text){if(alive())Toast.makeText(this,text,Toast.LENGTH_LONG).show();}
    private void closeDialog(){if(dialog!=null){dialog.dismiss();dialog=null;}}
    private void info(String title,String message){
        if(!alive())return;closeDialog();
        dialog=new AlertDialog.Builder(this).setTitle(title).setMessage(message)
            .setPositiveButton("Понятно",null).create();dialog.show();
    }
    private long code(PackageInfo p){return Build.VERSION.SDK_INT>=28?p.getLongVersionCode():p.versionCode;}
    private int flags(){return Build.VERSION.SDK_INT>=28?PackageManager.GET_SIGNING_CERTIFICATES:PackageManager.GET_SIGNATURES;}
    private PackageInfo installed()throws Exception{return getPackageManager().getPackageInfo(getPackageName(),flags());}
    private String cert(PackageInfo p)throws Exception{
        Signature[] sig=Build.VERSION.SDK_INT>=28?(p.signingInfo==null?null:p.signingInfo.getApkContentsSigners()):p.signatures;
        if(sig==null||sig.length!=1)throw new IOException("APK signature missing or ambiguous");
        return hex(MessageDigest.getInstance("SHA-256").digest(sig[0].toByteArray()));
    }

    private void check(boolean manual){
        if(!alive())return;
        if(!UpdatePolicy.PACKAGE.equals(getPackageName())){
            if(manual)info("Обновления","Установи постоянную версию VEYRA. Тестовые сборки обновляются отдельно.");
            return;
        }
        if(!busy.compareAndSet(false,true)){if(manual)toast("Проверка уже выполняется");return;}
        if(manual)toast("Проверяю обновления…");
        worker.execute(()->{
            try{
                PackageInfo current=installed();
                if(!UpdatePolicy.CERT.equals(cert(current)))throw new IOException("Unexpected installed signature");
                UpdatePolicy update=downloadManifest();
                ui.post(()->{
                    busy.set(false);
                    getPreferences(0).edit().putLong("lastSuccessfulUpdateCheck",System.currentTimeMillis()).apply();
                    if(!alive())return;
                    if(update.newerThan(code(current)))offer(update,current.versionName);
                    else if(manual)info("VEYRA "+current.versionName,"У тебя уже актуальная версия.");
                });
            }catch(Exception e){
                ui.post(()->{busy.set(false);if(manual)info("Не удалось проверить обновления","Проверь интернет и попробуй ещё раз.");});
            }
        });
    }

    private void offer(UpdatePolicy update,String current){
        if(!alive())return;
        closeDialog();
        String summary="Установлено: "+current+"\nНовая версия: "+update.versionName+
            "\nРазмер: "+String.format(Locale.ROOT,"%.1f",update.bytes/1048576.0)+" МБ"+
            "\n\nОбновление установится поверх игры. Настройки сохранятся.";
        dialog=new AlertDialog.Builder(this).setTitle("Доступно обновление VEYRA").setMessage(summary)
            .setNegativeButton("Позже",null)
            .setPositiveButton("Скачать",(d,w)->download(update)).create();
        dialog.show();
    }

    private HttpURLConnection open(String address)throws Exception{
        URL url=new URL(address);
        for(int hops=0;hops<6;hops++){
            if(!UpdatePolicy.allowedHttps(url.toString()))throw new IOException("Untrusted download URL");
            HttpURLConnection conn=(HttpURLConnection)url.openConnection();
            conn.setInstanceFollowRedirects(false);conn.setConnectTimeout(12000);conn.setReadTimeout(20000);
            conn.setRequestProperty("User-Agent","VEYRA-Android-Updater");conn.setRequestProperty("Accept-Encoding","identity");
            int response=conn.getResponseCode();
            if(response==301||response==302||response==303||response==307||response==308){
                String location=conn.getHeaderField("Location");conn.disconnect();
                if(location==null)throw new IOException("Missing redirect");
                url=new URL(url,location);continue;
            }
            if(response!=200){conn.disconnect();throw new IOException("HTTP "+response);}
            return conn;
        }
        throw new IOException("Too many redirects");
    }
    private UpdatePolicy downloadManifest()throws Exception{
        HttpURLConnection conn=open(UpdatePolicy.MANIFEST);
        try(InputStream in=conn.getInputStream();ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] b=new byte[4096];int n;
            while((n=in.read(b))!=-1){if(out.size()+n>UpdatePolicy.MAX_MANIFEST)throw new IOException("Manifest too large");out.write(b,0,n);}
            JSONObject j=new JSONObject(new String(out.toByteArray(),StandardCharsets.UTF_8));
            if(j.getInt("schema")!=1)throw new IOException("Unsupported update schema");
            return new UpdatePolicy(j.getLong("versionCode"),j.getLong("bytes"),j.getString("versionName"),
                j.getString("sha256"),j.getString("url"),j.getString("packageName"),j.getString("signingCertSha256"));
        }finally{conn.disconnect();}
    }
    private void download(UpdatePolicy update){
        if(!alive()||!busy.compareAndSet(false,true))return;
        closeDialog();ready=null;
        final AtomicBoolean cancel=new AtomicBoolean(false);cancellation=cancel;
        LinearLayout view=new LinearLayout(this);view.setOrientation(LinearLayout.VERTICAL);
        int pad=(int)(22*getResources().getDisplayMetrics().density);view.setPadding(pad,pad,pad,pad/2);
        TextView message=new TextView(this);message.setText("Подготовка…");
        ProgressBar progress=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);
        progress.setMax(100);progress.setProgress(0);view.addView(message);view.addView(progress);
        dialog=new AlertDialog.Builder(this).setTitle("Загрузка VEYRA "+update.versionName).setView(view)
            .setCancelable(false).setNegativeButton("Отмена",(d,w)->cancel.set(true)).create();
        dialog.show();
        worker.execute(()->{
            File apk=UpdateProvider.apk(this), part=new File(apk.getParentFile(),"update.part.apk");
            boolean success=false;
            try{
                File directory=apk.getParentFile();if(!directory.isDirectory()&&!directory.mkdirs())throw new IOException("No cache");
                if(part.exists()&&!part.delete())throw new IOException("Old partial file");
                if(apk.isFile()&&verify(apk,update,cancel)){success=true;}
                else{
                    if(apk.exists()&&!apk.delete())throw new IOException("Old update file");
                    if(directory.getUsableSpace()<update.bytes+8L*1024L*1024L)throw new IOException("Not enough storage");
                    HttpURLConnection conn=open(update.url);
                    try(InputStream in=conn.getInputStream();FileOutputStream out=new FileOutputStream(part)){
                        byte[] block=new byte[64*1024];int n;long total=0,last=0;
                        while((n=in.read(block))!=-1){
                            if(cancel.get()||Thread.currentThread().isInterrupted())throw new InterruptedIOException();
                            total+=n;if(total>update.bytes)throw new IOException("Unexpected download size");
                            out.write(block,0,n);
                            long now=System.nanoTime();
                            if(now-last>=250000000L||total==update.bytes){
                                last=now;final long done=total;ui.post(()->{
                                    if(!cancel.get()&&alive()){
                                        progress.setProgress((int)(100L*done/update.bytes));
                                        message.setText(String.format(Locale.ROOT,"%.1f / %.1f МБ",done/1048576.0,update.bytes/1048576.0));
                                    }
                                });
                            }
                        }
                        out.getFD().sync();
                        if(total!=update.bytes)throw new IOException("Incomplete APK");
                    }finally{conn.disconnect();}
                    if(cancel.get())throw new InterruptedIOException();
                    ui.post(()->{if(alive()&&!cancel.get())message.setText("Проверяю подпись…");});
                    if(!verify(part,update,cancel))throw new IOException("APK integrity/signature mismatch");
                    if(!part.renameTo(apk))throw new IOException("Could not finalize APK");
                    success=true;
                }
            }catch(Exception ignored){}finally{if(part.exists())part.delete();}
            final boolean ok=success;
            ui.post(()->{
                cancellation=null;busy.set(false);closeDialog();
                if(!alive()||cancel.get())return;
                if(ok){ready=update;offerInstall(update);}
                else info("Обновление не скачано","Файл не прошёл проверку или загрузка прервалась. Повтори попытку; установленная игра не изменена.");
            });
        });
    }
    private boolean verify(File file,UpdatePolicy update,AtomicBoolean cancel)throws Exception{
        if(!file.isFile()||file.length()!=update.bytes)return false;
        MessageDigest digest=MessageDigest.getInstance("SHA-256");
        try(InputStream in=new FileInputStream(file)){
            byte[] b=new byte[64*1024];int n;
            while((n=in.read(b))!=-1){if(cancel.get())throw new InterruptedIOException();digest.update(b,0,n);}
        }
        String actual=hex(digest.digest());
        if(!update.sha256.equals(actual))return false;
        PackageInfo p=getPackageManager().getPackageArchiveInfo(file.getAbsolutePath(),flags());
        return p!=null&&update.newerThan(code(installed()))&&
            update.matchesArchive(p.packageName,code(p),cert(p),file.length(),actual)&&
            UpdatePolicy.CERT.equals(cert(installed()));
    }
    private void offerInstall(UpdatePolicy update){
        if(!alive())return;closeDialog();
        dialog=new AlertDialog.Builder(this).setTitle("Обновление готово")
            .setMessage("VEYRA "+update.versionName+" скачана и проверена. Нажми «Установить», затем подтверди обновление в Android.")
            .setNegativeButton("Позже",null).setPositiveButton("Установить",(d,w)->install()).create();
        dialog.show();
    }
    private void install(){
        if(!alive()||ready==null||!UpdateProvider.apk(this).isFile())return;
        if(!getPackageManager().canRequestPackageInstalls()){
            closeDialog();
            dialog=new AlertDialog.Builder(this).setTitle("Разрешение Android")
                .setMessage("Один раз разреши VEYRA устанавливать обновления. Затем Android покажет системное подтверждение установки.")
                .setNegativeButton("Отмена",null).setPositiveButton("Открыть настройки",(d,w)->{
                    try{
                        permissionPending=true;
                        startActivityForResult(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+getPackageName())),INSTALL_PERMISSION);
                    }catch(Exception e){permissionPending=false;info("Разрешение не открыто","Разреши установку приложений из VEYRA в настройках Android.");}
                }).create();dialog.show();return;
        }
        // Revalidate the private cached file immediately before granting the
        // installer temporary read access. No silent install or downgrade.
        if(!busy.compareAndSet(false,true))return;
        final UpdatePolicy update=ready;
        worker.execute(()->{
            boolean ok=false;try{ok=verify(UpdateProvider.apk(this),update,new AtomicBoolean(false));}catch(Exception ignored){}
            final boolean verified=ok;
            ui.post(()->{
                busy.set(false);if(!alive())return;
                if(!verified){ready=null;info("Проверка не пройдена","Скачай обновление заново.");return;}
                try{
                    Uri uri=Uri.parse("content://"+getPackageName()+".updates/update.apk");
                    Intent intent=new Intent(Intent.ACTION_VIEW).setDataAndType(uri,"application/vnd.android.package-archive");
                    intent.setClipData(ClipData.newRawUri("VEYRA update",uri));
                    intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    startActivity(intent);
                }catch(Exception e){info("Не удалось открыть установку","Попробуй ещё раз через меню обновлений.");}
            });
        });
    }
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        if(request==INSTALL_PERMISSION&&permissionPending){
            permissionPending=false;ui.postDelayed(()->{
                if(alive()&&getPackageManager().canRequestPackageInstalls())install();
                else if(alive())toast("Разрешение не выдано. Обновление сохранено.");
            },350L);
        }
    }
    private static String hex(byte[] data){
        StringBuilder b=new StringBuilder(data.length*2);
        for(byte v:data){b.append(Character.forDigit((v>>4)&15,16));b.append(Character.forDigit(v&15,16));}
        return b.toString();
    }
}
