package kz.veyra.app;

import java.net.URI;
import java.util.Locale;

/** Pure-Java validation shared by Android and host regression tests. */
final class UpdatePolicy {
    static final String PACKAGE = "kz.veyra.drive";
    static final String CERT = "a56ec36775d0e9c9b3a51f86f19436740a7b45bfaab544e876e6a1b510814d0c";
    static final String BASE = "https://github.com/Aleksandr-pro/veyra/releases/";
    static final String MANIFEST = BASE + "latest/download/VEYRA-update.json";
    static final long MAX_APK = 350L * 1024L * 1024L;
    static final long MAX_MANIFEST = 16L * 1024L;
    final long versionCode, bytes;
    final String versionName, sha256, url;

    UpdatePolicy(long versionCode, long bytes, String versionName, String sha256,
                 String url, String packageName, String cert) {
        if (!PACKAGE.equals(packageName) || !CERT.equals(cert))
            throw new IllegalArgumentException("Wrong application or signing certificate");
        if (versionCode <= 0 || versionCode > 2100000000L || bytes <= 0 || bytes > MAX_APK)
            throw new IllegalArgumentException("Invalid version code or APK size");
        if (versionName == null || !versionName.matches("[0-9]{1,4}\\.[0-9]{1,4}\\.[0-9]{1,4}"))
            throw new IllegalArgumentException("Invalid version");
        if (sha256 == null || !sha256.matches("[a-fA-F0-9]{64}"))
            throw new IllegalArgumentException("Invalid SHA-256");
        String expected = BASE + "download/veyra-v" + versionName + "/VEYRA-arm64.apk";
        if (!expected.equals(url)) throw new IllegalArgumentException("Invalid release URL");
        this.versionCode=versionCode; this.bytes=bytes; this.versionName=versionName;
        this.sha256=sha256.toLowerCase(Locale.ROOT); this.url=expected;
    }

    boolean newerThan(long installed) { return versionCode > installed; }
    boolean matchesArchive(String pkg, long code, String cert, long size, String hash) {
        return PACKAGE.equals(pkg) && versionCode == code && CERT.equals(cert) &&
            size == bytes && sha256.equalsIgnoreCase(hash);
    }

    static boolean allowedHttps(String s) {
        try {
            URI u = new URI(s);
            if (!"https".equalsIgnoreCase(u.getScheme()) || u.getUserInfo()!=null ||
                (u.getPort()!=-1 && u.getPort()!=443) || u.getFragment()!=null) return false;
            String host = u.getHost();
            if (host==null) return false;
            host=host.toLowerCase(Locale.ROOT);
            if ("github.com".equals(host)) {
                String path=u.getRawPath();
                return path!=null && path.startsWith("/Aleksandr-pro/veyra/releases/");
            }
            return "release-assets.githubusercontent.com".equals(host) ||
                   "objects.githubusercontent.com".equals(host) ||
                   "github-releases.githubusercontent.com".equals(host);
        } catch (Exception e) { return false; }
    }
}
