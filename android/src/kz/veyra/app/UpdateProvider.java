package kz.veyra.app;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

/** Read-only, one-file provider. Only a temporarily granted URI can read it. */
public final class UpdateProvider extends ContentProvider {
    static File apk(android.content.Context context) {
        return new File(new File(context.getCacheDir(), "veyra_updates"), "update.apk");
    }
    private File checked(Uri uri) {
        if (getContext()==null || !"content".equals(uri.getScheme()) ||
            !(getContext().getPackageName()+".updates").equals(uri.getAuthority()) ||
            !"/update.apk".equals(uri.getPath()) || uri.getQuery()!=null)
            throw new SecurityException("Unrecognized update URI");
        return apk(getContext());
    }
    @Override public boolean onCreate(){ return true; }
    @Override public ParcelFileDescriptor openFile(Uri uri,String mode) throws FileNotFoundException {
        File f=checked(uri);
        if (!"r".equals(mode) || !f.isFile()) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(f,ParcelFileDescriptor.MODE_READ_ONLY);
    }
    @Override public String getType(Uri uri){checked(uri);return "application/vnd.android.package-archive";}
    @Override public Cursor query(Uri uri,String[] projection,String selection,String[] args,String sort){
        File f=checked(uri);
        String[] columns=projection!=null?projection:new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE};
        MatrixCursor cursor=new MatrixCursor(columns,1);Object[] row=new Object[columns.length];
        for(int i=0;i<columns.length;i++){
            if(OpenableColumns.DISPLAY_NAME.equals(columns[i]))row[i]="VEYRA-arm64.apk";
            else if(OpenableColumns.SIZE.equals(columns[i]))row[i]=f.length();
        }
        cursor.addRow(row);return cursor;
    }
    @Override public Uri insert(Uri uri,ContentValues v){throw new UnsupportedOperationException();}
    @Override public int delete(Uri uri,String s,String[] a){throw new UnsupportedOperationException();}
    @Override public int update(Uri uri,ContentValues v,String s,String[] a){throw new UnsupportedOperationException();}
}
