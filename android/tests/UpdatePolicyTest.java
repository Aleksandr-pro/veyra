package kz.veyra.app;
public final class UpdatePolicyTest {
    static final String HASH="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    static final String URL=UpdatePolicy.BASE+"download/veyra-v0.8.9/VEYRA-arm64.apk";
    static void yes(boolean x){if(!x)throw new AssertionError();}
    static void rejects(Runnable r){try{r.run();throw new AssertionError("accepted invalid input");}catch(IllegalArgumentException expected){}}
    public static void main(String[] args){
        UpdatePolicy u=new UpdatePolicy(37,22_000_000,"0.8.9",HASH,URL,UpdatePolicy.PACKAGE,UpdatePolicy.CERT);
        yes(u.newerThan(36));yes(!u.newerThan(37));yes(!u.newerThan(38));
        yes(u.matchesArchive(UpdatePolicy.PACKAGE,37,UpdatePolicy.CERT,22_000_000,HASH));
        yes(!u.matchesArchive("other.app",37,UpdatePolicy.CERT,22_000_000,HASH));
        yes(!u.matchesArchive(UpdatePolicy.PACKAGE,37,HASH,22_000_000,HASH));
        yes(!u.matchesArchive(UpdatePolicy.PACKAGE,36,UpdatePolicy.CERT,22_000_000,HASH));
        yes(!u.matchesArchive(UpdatePolicy.PACKAGE,37,UpdatePolicy.CERT,21_000_000,HASH));
        yes(!u.matchesArchive(UpdatePolicy.PACKAGE,37,UpdatePolicy.CERT,22_000_000,"bad"));
        rejects(()->new UpdatePolicy(37,0,"0.8.9",HASH,URL,UpdatePolicy.PACKAGE,UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(37,UpdatePolicy.MAX_APK+1,"0.8.9",HASH,URL,UpdatePolicy.PACKAGE,UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(0,1,"0.8.9",HASH,URL,UpdatePolicy.PACKAGE,UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(37,1,"0.8.9","bad",URL,UpdatePolicy.PACKAGE,UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(37,1,"0.8.9",HASH,"https://evil.example/apk",UpdatePolicy.PACKAGE,UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(37,1,"0.8.9",HASH,URL,"other.app",UpdatePolicy.CERT));
        rejects(()->new UpdatePolicy(37,1,"0.8.9",HASH,URL,UpdatePolicy.PACKAGE,HASH));
        yes(UpdatePolicy.allowedHttps(UpdatePolicy.MANIFEST));
        yes(UpdatePolicy.allowedHttps("https://release-assets.githubusercontent.com/a?q=123"));
        yes(!UpdatePolicy.allowedHttps("http://github.com/Aleksandr-pro/veyra/releases/a"));
        yes(!UpdatePolicy.allowedHttps("https://github.com.evil.example/Aleksandr-pro/veyra/releases/a"));
        yes(!UpdatePolicy.allowedHttps("https://github.com/other/repo/releases/a"));
        yes(!UpdatePolicy.allowedHttps("https://user@github.com/Aleksandr-pro/veyra/releases/a"));
        System.out.println("21 update policy assertions passed");
    }
}
