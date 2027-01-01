// Android API 26+. Use a thread-local JNI environment on the native
// render worker. Never pass the UI thread's JNIEnv across threads.
use jni_sys::{jobject, jvalue, JNIEnv, JavaVM, JNI_OK};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};

pub(super) struct Haptics {
    vm: *mut JavaVM,
    env: *mut JNIEnv,
    activity: jobject,
}
impl Haptics {
    pub(super) unsafe fn attach(vm: *mut JavaVM, activity: jobject) -> Option<Self> {
        let mut env: *mut c_void = null_mut();
        if (**vm).AttachCurrentThread?(vm, &mut env, null_mut()) != JNI_OK {
            return None;
        }
        Some(Self {
            vm,
            env: env.cast(),
            activity,
        })
    }
    pub(super) unsafe fn play(&self, amplitude: u8) {
        let env = self.env;
        let j = &**env;
        if (j.PushLocalFrame.unwrap())(env, 12) == JNI_OK {
            self.pulse(amplitude);
            if (j.ExceptionCheck.unwrap())(env) != 0 {
                (j.ExceptionClear.unwrap())(env);
            }
            (j.PopLocalFrame.unwrap())(env, null_mut());
        } else {
            (j.ExceptionClear.unwrap())(env);
        }
    }
    /// Reuse the render thread's attached JNI environment; the Activity
    /// dispatches the actual dialog to Android's main thread.
    pub(super) unsafe fn request_update(&self) {
        let env = self.env;
        let j = &**env;
        if (j.PushLocalFrame.unwrap())(env, 4) == JNI_OK {
            let class = (j.GetObjectClass.unwrap())(env, self.activity);
            if !class.is_null() && (j.ExceptionCheck.unwrap())(env) == 0 {
                let method = (j.GetMethodID.unwrap())(env, class,
                    c"onNativeCheckUpdates".as_ptr(), c"()V".as_ptr());
                if !method.is_null() && (j.ExceptionCheck.unwrap())(env) == 0 {
                    (j.CallVoidMethodA.unwrap())(env, self.activity, method, null());
                }
            }
            // Older preview activities may not expose the Java method.
            // Clearing the exception leaves the driving game functional.
            if (j.ExceptionCheck.unwrap())(env) != 0 {
                (j.ExceptionClear.unwrap())(env);
            }
            (j.PopLocalFrame.unwrap())(env, null_mut());
        } else {
            (j.ExceptionClear.unwrap())(env);
        }
    }
    /// Loading-stage notification only: Java posts it to the UI thread and
    /// does not block the native renderer or retain any cross-thread JNIEnv.
    pub(super) unsafe fn loading_stage(&self, stage:i32){
        let env=self.env;let j=&**env;
        if (j.PushLocalFrame.unwrap())(env,4)==JNI_OK{
            let class=(j.GetObjectClass.unwrap())(env,self.activity);
            if !class.is_null()&&(j.ExceptionCheck.unwrap())(env)==0{
                let method=(j.GetMethodID.unwrap())(env,class,c"onNativeLoadingStage".as_ptr(),c"(I)V".as_ptr());
                if !method.is_null()&&(j.ExceptionCheck.unwrap())(env)==0{
                    (j.CallVoidMethodA.unwrap())(env,self.activity,method,&jvalue{i:stage});
                }
            }
            if (j.ExceptionCheck.unwrap())(env)!=0{(j.ExceptionClear.unwrap())(env);}
            (j.PopLocalFrame.unwrap())(env,null_mut());
        }else{(j.ExceptionClear.unwrap())(env);}
    }
    // An unavailable vibrator or an OEM rejection must not stop the game.
    unsafe fn pulse(&self, amplitude: u8) {
        let env = self.env;
        let j = &**env;
        macro_rules! checked {
            ($expr:expr) => {{
                let value = $expr;
                if (j.ExceptionCheck.unwrap())(env) != 0 || value.is_null() {
                    return;
                }
                value
            }};
        }
        let class = checked!((j.GetObjectClass.unwrap())(env, self.activity));
        let service = checked!((j.GetMethodID.unwrap())(
            env,
            class,
            c"getSystemService".as_ptr(),
            c"(Ljava/lang/String;)Ljava/lang/Object;".as_ptr()
        ));
        let name = checked!((j.NewStringUTF.unwrap())(env, c"vibrator".as_ptr()));
        let vibrator = checked!((j.CallObjectMethodA.unwrap())(
            env,
            self.activity,
            service,
            &jvalue { l: name }
        ));
        let vclass = checked!((j.GetObjectClass.unwrap())(env, vibrator));
        let available = checked!((j.GetMethodID.unwrap())(
            env,
            vclass,
            c"hasVibrator".as_ptr(),
            c"()Z".as_ptr()
        ));
        let present = (j.CallBooleanMethodA.unwrap())(env, vibrator, available, null());
        if (j.ExceptionCheck.unwrap())(env) != 0 || present == 0 {
            return;
        }
        let fx = checked!((j.FindClass.unwrap())(
            env,
            c"android/os/VibrationEffect".as_ptr()
        ));
        let one_shot = checked!((j.GetStaticMethodID.unwrap())(
            env,
            fx,
            c"createOneShot".as_ptr(),
            c"(JI)Landroid/os/VibrationEffect;".as_ptr()
        ));
        let args = [
            jvalue {
                j: if amplitude > 55 { 20 } else { 10 },
            },
            jvalue {
                i: amplitude as i32,
            },
        ];
        let effect = checked!((j.CallStaticObjectMethodA.unwrap())(
            env,
            fx,
            one_shot,
            args.as_ptr()
        ));
        let play = checked!((j.GetMethodID.unwrap())(
            env,
            vclass,
            c"vibrate".as_ptr(),
            c"(Landroid/os/VibrationEffect;)V".as_ptr()
        ));
        (j.CallVoidMethodA.unwrap())(env, vibrator, play, &jvalue { l: effect });
    }
}
impl Drop for Haptics {
    fn drop(&mut self) {
        unsafe {
            ((**self.vm).DetachCurrentThread.unwrap())(self.vm);
        }
    }
}
