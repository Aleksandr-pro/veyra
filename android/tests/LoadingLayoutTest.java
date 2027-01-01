package kz.veyra.app;
public final class LoadingLayoutTest {
    private static void yes(boolean condition){if(!condition)throw new AssertionError();}
    public static void main(String[] args){
        int[][] cases={{1440,810,0,0,0,0},{2340,1080,80,0,80,0},{1280,800,0,0,0,0},{1024,768,0,25,0,25},{3200,1440,150,0,0,0}};
        for(int[] c:cases){
            LoadingLayout l=new LoadingLayout(c[0],c[1],c[2],c[3],c[4],c[5]);
            yes(l.left>=c[2]&&l.right<=c[0]-c[4]&&l.top>=c[3]&&l.bottom<=c[1]-c[5]);
            yes(l.titleY-l.unit*.20f>l.top);
            yes(l.titleY+l.unit*.04f<l.progressY-l.unit*.019f);
            yes(l.left+l.trackWidth<l.right&&l.progressY<l.bottom);
        }
        yes(LoadingLayout.segment(1)==0);yes(LoadingLayout.segment(2)==1);
        yes(LoadingLayout.segment(3)==1);yes(LoadingLayout.segment(4)==2);
        yes(!LoadingLayout.label(1).equals(LoadingLayout.label(2)));
        yes(!LoadingLayout.label(2).equals(LoadingLayout.label(3)));
        yes(!LoadingLayout.label(3).equals(LoadingLayout.label(4)));
        System.out.println("PASS 5 aspect/cutout layouts and real startup stage labels");
    }
}
