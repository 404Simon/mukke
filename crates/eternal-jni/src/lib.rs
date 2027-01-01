use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use eternal_walk::{Song, Walk};
use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteBuffer, JClass, JIntArray, JString};
use jni::strings::JNIString;
use jni::sys::{jdouble, jint, jlong};
use jni::{Env, EnvUnowned, jni_str};

type Result<T> = std::result::Result<T, String>;

fn guard<'local, T: Default>(
    env: &mut EnvUnowned<'local>,
    body: impl FnOnce(&mut Env<'local>) -> Result<T>,
) -> T {
    env.with_env(|env| {
        let message = match catch_unwind(AssertUnwindSafe(|| body(env))) {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(message)) => message,
            Err(_) => "the eternal engine crashed".to_owned(),
        };
        env.throw_new(jni_str!("java/io/IOException"), JNIString::from(message))?;
        Ok::<_, jni::errors::Error>(T::default())
    })
    .resolve::<LogErrorAndDefault>()
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn to_int(value: usize) -> Result<jint> {
    jint::try_from(value).map_err(message)
}

fn into_handle<T>(value: T) -> jlong {
    Box::into_raw(Box::new(value)) as jlong
}

// SAFETY: Kotlin passes handles made by `into_handle` and frees each exactly once, after its last use.
unsafe fn borrow<'a, T>(handle: jlong) -> &'a mut T {
    unsafe { &mut *(handle as *mut T) }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_mukke_app_player_EternalCore_openSong(
    mut env: EnvUnowned,
    _class: JClass,
    path: JString,
    prepared: JString,
) -> jlong {
    guard(&mut env, |env| {
        let path = path.try_to_string(env).map_err(message)?;
        let prepared = prepared.try_to_string(env).map_err(message)?;
        Song::open(Path::new(&path), &prepared).map(|song| into_handle(Arc::new(song)))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_mukke_app_player_EternalCore_describeSong<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass,
    song: jlong,
) -> JIntArray<'local> {
    guard(&mut env, |env| {
        let song = unsafe { borrow::<Arc<Song>>(song) };
        let rate = jint::try_from(song.sample_rate).map_err(message)?;
        int_array(
            env,
            &[rate, to_int(song.channels)?, to_int(song.longest_beat())?],
        )
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_mukke_app_player_EternalCore_closeSong(
    _env: EnvUnowned,
    _class: JClass,
    song: jlong,
) {
    drop(unsafe { Box::from_raw(song as *mut Arc<Song>) });
}

#[unsafe(no_mangle)]
#[expect(clippy::cast_sign_loss)]
extern "system" fn Java_com_mukke_app_player_EternalCore_startWalk(
    mut env: EnvUnowned,
    _class: JClass,
    song: jlong,
    seconds: jdouble,
    seed: jlong,
) -> jlong {
    guard(&mut env, |_| {
        let song = unsafe { borrow::<Arc<Song>>(song) };
        Ok(into_handle(Walk::new(
            Arc::clone(song),
            seconds,
            seed as u64,
        )))
    })
}

#[unsafe(no_mangle)]
#[expect(clippy::cast_ptr_alignment)]
extern "system" fn Java_com_mukke_app_player_EternalCore_playBeat<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass,
    walk: jlong,
    output: JByteBuffer,
) -> JIntArray<'local> {
    guard(&mut env, |env| {
        let walk = unsafe { borrow::<Walk>(walk) };
        let address = env.get_direct_buffer_address(&output).map_err(message)?;
        let capacity = env.get_direct_buffer_capacity(&output).map_err(message)?;
        // SAFETY: the JVM keeps the direct buffer alive for this call and aligns it for shorts.
        let samples =
            unsafe { std::slice::from_raw_parts_mut(address.cast::<i16>(), capacity / 2) };
        let played = walk.play_beat(samples);
        int_array(
            env,
            &[
                to_int(played.beat)?,
                played.jumped_from.map_or(Ok(-1), to_int)?,
                to_int(played.first_frame)?,
                to_int(played.frames)?,
            ],
        )
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_mukke_app_player_EternalCore_stopWalk(
    _env: EnvUnowned,
    _class: JClass,
    walk: jlong,
) {
    drop(unsafe { Box::from_raw(walk as *mut Walk) });
}

fn int_array<'local>(env: &mut Env<'local>, values: &[jint]) -> Result<JIntArray<'local>> {
    let array = env.new_int_array(values.len()).map_err(message)?;
    array.set_region(env, 0, values).map_err(message)?;
    Ok(array)
}
