package kz.veyra.app;

/** Pure layout math, shared by the view and host tests. */
final class LoadingLayout {
    final float unit,left,right,top,bottom,titleY,progressY,trackWidth;
    LoadingLayout(int w,int h,int insetL,int insetT,int insetR,int insetB){
        unit=Math.min(h,w/1.5f);
        float margin=Math.max(14f,unit*.066f);
        left=Math.max(margin,insetL+unit*.022f);
        right=Math.min(w-margin,w-insetR-unit*.022f);
        top=Math.max(unit*.052f,insetT+unit*.022f);
        bottom=Math.min(h-unit*.071f,h-insetB-unit*.022f);
        titleY=top+(bottom-top)*.54f;
        progressY=bottom-unit*.058f;
        trackWidth=Math.min((right-left)*.48f,unit*.70f);
    }
    static int segment(int stage){
        return stage<=1?0:stage<=3?1:2;
    }
    static String label(int stage){
        switch(stage){
            case 1:return "ЗАГРУЗКА МИРА";
            case 2:return "НАСТРОЙКА ГРАФИКИ";
            case 3:return "РЕЖИМ СОВМЕСТИМОСТИ";
            default:return "ПЕРВЫЙ КАДР";
        }
    }
}
