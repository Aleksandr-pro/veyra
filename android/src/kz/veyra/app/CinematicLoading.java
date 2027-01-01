package kz.veyra.app;

import android.content.Context;
import android.graphics.*;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowInsets;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** A lightweight native Android overlay using only HUD-free real game captures.
 * It never owns or replaces the NativeActivity rendering surface. */
final class CinematicLoading extends View {
    private static final String[] IMAGES={"loading_coast","loading_meridian","loading_bridge"};
    private static final String[] PLACES={"ПОБЕРЕЖЬЕ  /  ЗАКАТ","МЕРИДИАН  /  ДОЖДЬ","БЕРЁЗОВКА  /  МОСТ"};
    private static final long INTERVAL_MS=2800, FADE_MS=420;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private final ExecutorService decode=Executors.newSingleThreadExecutor();
    private final Paint bitmapPaint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
    private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint gradientPaint=new Paint();
    private final RectF target=new RectF();
    private final Path chevron=new Path();
    private final Typeface title=Typeface.create("sans-serif-black",Typeface.ITALIC);
    private final Typeface medium=Typeface.create("sans-serif-medium",Typeface.NORMAL);
    private Bitmap current,next;
    private int index,nextIndex,stage=1;
    private long fadeStart;
    private boolean closed,active,decoding;
    private LoadingLayout layout;
    private Shader sideGradient,bottomGradient,topGradient;
    private final Runnable advance=this::loadNext;

    CinematicLoading(Context context){
        super(context);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        setFocusable(false);setClickable(true);
        // Only a single first compressed game image is decoded on the UI
        // thread. Other captures are loaded lazily while startup is active.
        current=load(0);
    }
    private Bitmap load(int id){
        try{
            int res=getResources().getIdentifier(IMAGES[id],"drawable",getContext().getPackageName());
            if(res==0)return null;
            BitmapFactory.Options o=new BitmapFactory.Options();
            o.inScaled=false;o.inPreferredConfig=Bitmap.Config.ARGB_8888;
            return BitmapFactory.decodeResource(getResources(),res,o);
        }catch(RuntimeException|OutOfMemoryError ignored){return null;}
    }
    void setStage(int value){
        if(closed||value<1||value>4)return;
        stage=value;invalidate();
    }
    void setActive(boolean value){
        if(closed)return;
        active=value;ui.removeCallbacks(advance);
        if(active){
            if(next!=null)postInvalidateOnAnimation();
            else schedule();
        }
    }
    private void schedule(){
        ui.removeCallbacks(advance);
        if(active&&!closed&&!decoding&&next==null)ui.postDelayed(advance,INTERVAL_MS);
    }
    private void loadNext(){
        if(closed||!active||decoding||next!=null)return;
        decoding=true;
        final int n=(index+1)%IMAGES.length;
        try{
            decode.execute(()->{
                final Bitmap loaded=load(n);
                ui.post(()->{
                    decoding=false;
                    if(closed||!active)return;
                    if(loaded==null){schedule();return;}
                    next=loaded;nextIndex=n;fadeStart=SystemClock.uptimeMillis();
                    postInvalidateOnAnimation();
                });
            });
        }catch(RuntimeException ignored){decoding=false;}
    }
    void close(){
        if(closed)return;
        closed=true;active=false;ui.removeCallbacksAndMessages(null);
        decode.shutdownNow();current=null;next=null;
    }
    @Override protected void onDetachedFromWindow(){
        close();super.onDetachedFromWindow();
    }
    @Override protected void onSizeChanged(int w,int h,int oldW,int oldH){
        super.onSizeChanged(w,h,oldW,oldH);updateLayout(w,h);
    }
    @Override public WindowInsets onApplyWindowInsets(WindowInsets insets){
        updateLayout(getWidth(),getHeight());return super.onApplyWindowInsets(insets);
    }
    private void updateLayout(int w,int h){
        if(w<=0||h<=0)return;
        int l=0,t=0,r=0,b=0;
        if(Build.VERSION.SDK_INT>=28&&getRootWindowInsets()!=null){
            DisplayCutout cutout=getRootWindowInsets().getDisplayCutout();
            if(cutout!=null){l=cutout.getSafeInsetLeft();t=cutout.getSafeInsetTop();r=cutout.getSafeInsetRight();b=cutout.getSafeInsetBottom();}
        }
        layout=new LoadingLayout(w,h,l,t,r,b);
        sideGradient=new LinearGradient(0,0,w*.71f,0,new int[]{0xDA08111B,0x9A0A1320,0x00070A0E},new float[]{0,.48f,1},Shader.TileMode.CLAMP);
        bottomGradient=new LinearGradient(0,h*.62f,0,h,new int[]{0x00060B13,0xC4070E19},null,Shader.TileMode.CLAMP);
        topGradient=new LinearGradient(0,0,0,h*.24f,new int[]{0x75060B13,0x00060B13},null,Shader.TileMode.CLAMP);
    }
    private void image(Canvas c,Bitmap b,int alpha){
        if(b==null)return;
        float scale=Math.max(getWidth()/(float)b.getWidth(),getHeight()/(float)b.getHeight());
        float w=b.getWidth()*scale,h=b.getHeight()*scale;
        target.set((getWidth()-w)*.5f,(getHeight()-h)*.5f,(getWidth()+w)*.5f,(getHeight()+h)*.5f);
        bitmapPaint.setAlpha(alpha);c.drawBitmap(b,null,target,bitmapPaint);
    }
    private void overlay(Canvas c,Shader shader){
        gradientPaint.setShader(shader);c.drawRect(0,0,getWidth(),getHeight(),gradientPaint);
    }
    private void text(Canvas c,String value,float x,float y,float size,int color,Typeface font,Paint.Align align){
        paint.setShader(null);paint.setStyle(Paint.Style.FILL);paint.setColor(color);
        paint.setTypeface(font);paint.setTextSize(size);paint.setTextAlign(align);c.drawText(value,x,y,paint);
    }
    private void wordmark(Canvas c,LoadingLayout l){
        float u=l.unit,x=l.left,y=l.titleY,size=u*.108f;
        // Original VEYRA chevrons rendered as a crisp vector mark.
        paint.setColor(0xFFEFF6FF);paint.setStyle(Paint.Style.STROKE);paint.setStrokeJoin(Paint.Join.ROUND);
        paint.setStrokeCap(Paint.Cap.ROUND);paint.setStrokeWidth(u*.0050f);
        float mark=u*.057f,top=y-u*.20f;
        for(int i=0;i<3;i++){
            float dy=i*u*.017f;chevron.reset();chevron.moveTo(x,top+dy);chevron.lineTo(x+mark*.5f,top+dy+mark*.44f);chevron.lineTo(x+mark,top+dy);c.drawPath(chevron,paint);
        }
        paint.setStyle(Paint.Style.FILL);paint.setColor(0xFFFF713D);c.drawRoundRect(x+mark+u*.018f,top+u*.006f,x+mark+u*.081f,top+u*.012f,u*.003f,u*.003f,paint);
        text(c,"О Т К Р Ы Т Ы Й   М И Р",x+mark+u*.018f,top+u*.043f,u*.022f,0xFFE1EBF4,medium,Paint.Align.LEFT);
        paint.setTypeface(title);paint.setTextSize(size);paint.setColor(0xFFF6FAFF);paint.setTextAlign(Paint.Align.LEFT);
        float xx=x;
        for(char ch:"VEYRA".toCharArray()){
            String s=String.valueOf(ch);c.drawText(s,xx,y,paint);xx+=paint.measureText(s)+u*.013f;
        }
        text(c,"С В О Б О Д А    Д В И Ж Е Н И Я",x+u*.004f,y+u*.040f,u*.023f,0xFFB4C8DA,medium,Paint.Align.LEFT);
    }
    @Override protected void onDraw(Canvas c){
        super.onDraw(c);if(closed)return;
        if(layout==null)updateLayout(getWidth(),getHeight());
        if(layout==null)return;
        c.drawColor(0xFF0B131C);
        int shown=index;
        image(c,current,255);
        if(next!=null){
            float t=Math.min(1f,(SystemClock.uptimeMillis()-fadeStart)/(float)FADE_MS);
            float eased=t*t*(3f-2f*t);image(c,next,Math.round(255*eased));
            if(t>=.5f)shown=nextIndex;
            if(t>=1f){current=next;next=null;index=nextIndex;schedule();}
            else if(active)postInvalidateOnAnimation();
        }
        overlay(c,sideGradient);overlay(c,bottomGradient);overlay(c,topGradient);
        LoadingLayout l=layout;float u=l.unit;
        text(c,"V E Y R A   /   W O R L D",l.left,l.top+u*.017f,u*.021f,0xFFC1D6E9,medium,Paint.Align.LEFT);
        text(c,PLACES[shown],l.right,l.top+u*.017f,u*.023f,0xFFF1F6FB,medium,Paint.Align.RIGHT);
        wordmark(c,l);
        int segment=LoadingLayout.segment(stage);
        text(c,LoadingLayout.label(stage),l.left,l.progressY-u*.019f,u*.0255f,0xFFF0F6FC,medium,Paint.Align.LEFT);
        text(c,String.format(java.util.Locale.ROOT,"%02d / 03",segment+1),l.left+l.trackWidth,l.progressY-u*.019f,u*.024f,0xFFB8CADD,medium,Paint.Align.RIGHT);
        float gap=u*.008f,sw=(l.trackWidth-2*gap)/3f,thickness=u*.006f;
        for(int i=0;i<3;i++){
            float x=l.left+i*(sw+gap);
            paint.setColor(i==segment?0xFFFF713D:i<segment?0xFFCAD8E6:0x665F788C);
            c.drawRoundRect(x,l.progressY,x+sw,l.progressY+thickness,thickness*.5f,thickness*.5f,paint);
        }
        text(c,"ЗАГРУЗКА ИГРЫ",l.left,l.bottom+u*.018f,u*.016f,0xFF8299AC,medium,Paint.Align.LEFT);
    }
}
