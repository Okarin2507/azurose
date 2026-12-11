// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'player.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$PlayerEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PlayerEvent()';
}


}

/// @nodoc
class $PlayerEventCopyWith<$Res>  {
$PlayerEventCopyWith(PlayerEvent _, $Res Function(PlayerEvent) __);
}


/// Adds pattern-matching-related methods to [PlayerEvent].
extension PlayerEventPatterns on PlayerEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PlayerEvent_Position value)?  position,TResult Function( PlayerEvent_Duration value)?  duration,TResult Function( PlayerEvent_Paused value)?  paused,TResult Function( PlayerEvent_Track value)?  track,TResult Function( PlayerEvent_Ended value)?  ended,TResult Function( PlayerEvent_Error value)?  error,TResult Function( PlayerEvent_Window value)?  window,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PlayerEvent_Position() when position != null:
return position(_that);case PlayerEvent_Duration() when duration != null:
return duration(_that);case PlayerEvent_Paused() when paused != null:
return paused(_that);case PlayerEvent_Track() when track != null:
return track(_that);case PlayerEvent_Ended() when ended != null:
return ended(_that);case PlayerEvent_Error() when error != null:
return error(_that);case PlayerEvent_Window() when window != null:
return window(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PlayerEvent_Position value)  position,required TResult Function( PlayerEvent_Duration value)  duration,required TResult Function( PlayerEvent_Paused value)  paused,required TResult Function( PlayerEvent_Track value)  track,required TResult Function( PlayerEvent_Ended value)  ended,required TResult Function( PlayerEvent_Error value)  error,required TResult Function( PlayerEvent_Window value)  window,}){
final _that = this;
switch (_that) {
case PlayerEvent_Position():
return position(_that);case PlayerEvent_Duration():
return duration(_that);case PlayerEvent_Paused():
return paused(_that);case PlayerEvent_Track():
return track(_that);case PlayerEvent_Ended():
return ended(_that);case PlayerEvent_Error():
return error(_that);case PlayerEvent_Window():
return window(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PlayerEvent_Position value)?  position,TResult? Function( PlayerEvent_Duration value)?  duration,TResult? Function( PlayerEvent_Paused value)?  paused,TResult? Function( PlayerEvent_Track value)?  track,TResult? Function( PlayerEvent_Ended value)?  ended,TResult? Function( PlayerEvent_Error value)?  error,TResult? Function( PlayerEvent_Window value)?  window,}){
final _that = this;
switch (_that) {
case PlayerEvent_Position() when position != null:
return position(_that);case PlayerEvent_Duration() when duration != null:
return duration(_that);case PlayerEvent_Paused() when paused != null:
return paused(_that);case PlayerEvent_Track() when track != null:
return track(_that);case PlayerEvent_Ended() when ended != null:
return ended(_that);case PlayerEvent_Error() when error != null:
return error(_that);case PlayerEvent_Window() when window != null:
return window(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( double secs)?  position,TResult Function( double secs)?  duration,TResult Function( bool paused)?  paused,TResult Function( int albumIndex,  int trackIndex,  String title,  String artist,  String album,  String? thumbPath,  String format)?  track,TResult Function()?  ended,TResult Function( String message)?  error,TResult Function( String action)?  window,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PlayerEvent_Position() when position != null:
return position(_that.secs);case PlayerEvent_Duration() when duration != null:
return duration(_that.secs);case PlayerEvent_Paused() when paused != null:
return paused(_that.paused);case PlayerEvent_Track() when track != null:
return track(_that.albumIndex,_that.trackIndex,_that.title,_that.artist,_that.album,_that.thumbPath,_that.format);case PlayerEvent_Ended() when ended != null:
return ended();case PlayerEvent_Error() when error != null:
return error(_that.message);case PlayerEvent_Window() when window != null:
return window(_that.action);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( double secs)  position,required TResult Function( double secs)  duration,required TResult Function( bool paused)  paused,required TResult Function( int albumIndex,  int trackIndex,  String title,  String artist,  String album,  String? thumbPath,  String format)  track,required TResult Function()  ended,required TResult Function( String message)  error,required TResult Function( String action)  window,}) {final _that = this;
switch (_that) {
case PlayerEvent_Position():
return position(_that.secs);case PlayerEvent_Duration():
return duration(_that.secs);case PlayerEvent_Paused():
return paused(_that.paused);case PlayerEvent_Track():
return track(_that.albumIndex,_that.trackIndex,_that.title,_that.artist,_that.album,_that.thumbPath,_that.format);case PlayerEvent_Ended():
return ended();case PlayerEvent_Error():
return error(_that.message);case PlayerEvent_Window():
return window(_that.action);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( double secs)?  position,TResult? Function( double secs)?  duration,TResult? Function( bool paused)?  paused,TResult? Function( int albumIndex,  int trackIndex,  String title,  String artist,  String album,  String? thumbPath,  String format)?  track,TResult? Function()?  ended,TResult? Function( String message)?  error,TResult? Function( String action)?  window,}) {final _that = this;
switch (_that) {
case PlayerEvent_Position() when position != null:
return position(_that.secs);case PlayerEvent_Duration() when duration != null:
return duration(_that.secs);case PlayerEvent_Paused() when paused != null:
return paused(_that.paused);case PlayerEvent_Track() when track != null:
return track(_that.albumIndex,_that.trackIndex,_that.title,_that.artist,_that.album,_that.thumbPath,_that.format);case PlayerEvent_Ended() when ended != null:
return ended();case PlayerEvent_Error() when error != null:
return error(_that.message);case PlayerEvent_Window() when window != null:
return window(_that.action);case _:
  return null;

}
}

}

/// @nodoc


class PlayerEvent_Position extends PlayerEvent {
  const PlayerEvent_Position({required this.secs}): super._();
  

 final  double secs;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_PositionCopyWith<PlayerEvent_Position> get copyWith => _$PlayerEvent_PositionCopyWithImpl<PlayerEvent_Position>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Position&&(identical(other.secs, secs) || other.secs == secs));
}


@override
int get hashCode {
    return Object.hash(runtimeType,secs);
}

@override
String toString() {
    return 'PlayerEvent.position(secs: $secs)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_PositionCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_PositionCopyWith(PlayerEvent_Position value, $Res Function(PlayerEvent_Position) _then) = _$PlayerEvent_PositionCopyWithImpl;
@useResult
$Res call({
 double secs
});




}
/// @nodoc
class _$PlayerEvent_PositionCopyWithImpl<$Res>
    implements $PlayerEvent_PositionCopyWith<$Res> {
  _$PlayerEvent_PositionCopyWithImpl(this._self, this._then);

  final PlayerEvent_Position _self;
  final $Res Function(PlayerEvent_Position) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? secs = null,}) {
  return _then(PlayerEvent_Position(
secs: null == secs ? _self.secs : secs // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class PlayerEvent_Duration extends PlayerEvent {
  const PlayerEvent_Duration({required this.secs}): super._();
  

 final  double secs;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_DurationCopyWith<PlayerEvent_Duration> get copyWith => _$PlayerEvent_DurationCopyWithImpl<PlayerEvent_Duration>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Duration&&(identical(other.secs, secs) || other.secs == secs));
}


@override
int get hashCode {
    return Object.hash(runtimeType,secs);
}

@override
String toString() {
    return 'PlayerEvent.duration(secs: $secs)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_DurationCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_DurationCopyWith(PlayerEvent_Duration value, $Res Function(PlayerEvent_Duration) _then) = _$PlayerEvent_DurationCopyWithImpl;
@useResult
$Res call({
 double secs
});




}
/// @nodoc
class _$PlayerEvent_DurationCopyWithImpl<$Res>
    implements $PlayerEvent_DurationCopyWith<$Res> {
  _$PlayerEvent_DurationCopyWithImpl(this._self, this._then);

  final PlayerEvent_Duration _self;
  final $Res Function(PlayerEvent_Duration) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? secs = null,}) {
  return _then(PlayerEvent_Duration(
secs: null == secs ? _self.secs : secs // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class PlayerEvent_Paused extends PlayerEvent {
  const PlayerEvent_Paused({required this.paused}): super._();
  

 final  bool paused;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_PausedCopyWith<PlayerEvent_Paused> get copyWith => _$PlayerEvent_PausedCopyWithImpl<PlayerEvent_Paused>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Paused&&(identical(other.paused, paused) || other.paused == paused));
}


@override
int get hashCode {
    return Object.hash(runtimeType,paused);
}

@override
String toString() {
    return 'PlayerEvent.paused(paused: $paused)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_PausedCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_PausedCopyWith(PlayerEvent_Paused value, $Res Function(PlayerEvent_Paused) _then) = _$PlayerEvent_PausedCopyWithImpl;
@useResult
$Res call({
 bool paused
});




}
/// @nodoc
class _$PlayerEvent_PausedCopyWithImpl<$Res>
    implements $PlayerEvent_PausedCopyWith<$Res> {
  _$PlayerEvent_PausedCopyWithImpl(this._self, this._then);

  final PlayerEvent_Paused _self;
  final $Res Function(PlayerEvent_Paused) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? paused = null,}) {
  return _then(PlayerEvent_Paused(
paused: null == paused ? _self.paused : paused // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class PlayerEvent_Track extends PlayerEvent {
  const PlayerEvent_Track({required this.albumIndex, required this.trackIndex, required this.title, required this.artist, required this.album, this.thumbPath, required this.format}): super._();
  

 final  int albumIndex;
 final  int trackIndex;
 final  String title;
 final  String artist;
 final  String album;
 final  String? thumbPath;
 final  String format;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_TrackCopyWith<PlayerEvent_Track> get copyWith => _$PlayerEvent_TrackCopyWithImpl<PlayerEvent_Track>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Track&&(identical(other.albumIndex, albumIndex) || other.albumIndex == albumIndex)&&(identical(other.trackIndex, trackIndex) || other.trackIndex == trackIndex)&&(identical(other.title, title) || other.title == title)&&(identical(other.artist, artist) || other.artist == artist)&&(identical(other.album, album) || other.album == album)&&(identical(other.thumbPath, thumbPath) || other.thumbPath == thumbPath)&&(identical(other.format, format) || other.format == format));
}


@override
int get hashCode {
    return Object.hash(runtimeType,albumIndex,trackIndex,title,artist,album,thumbPath,format);
}

@override
String toString() {
    return 'PlayerEvent.track(albumIndex: $albumIndex, trackIndex: $trackIndex, title: $title, artist: $artist, album: $album, thumbPath: $thumbPath, format: $format)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_TrackCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_TrackCopyWith(PlayerEvent_Track value, $Res Function(PlayerEvent_Track) _then) = _$PlayerEvent_TrackCopyWithImpl;
@useResult
$Res call({
 int albumIndex, int trackIndex, String title, String artist, String album, String? thumbPath, String format
});




}
/// @nodoc
class _$PlayerEvent_TrackCopyWithImpl<$Res>
    implements $PlayerEvent_TrackCopyWith<$Res> {
  _$PlayerEvent_TrackCopyWithImpl(this._self, this._then);

  final PlayerEvent_Track _self;
  final $Res Function(PlayerEvent_Track) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? albumIndex = null,Object? trackIndex = null,Object? title = null,Object? artist = null,Object? album = null,Object? thumbPath = freezed,Object? format = null,}) {
  return _then(PlayerEvent_Track(
albumIndex: null == albumIndex ? _self.albumIndex : albumIndex // ignore: cast_nullable_to_non_nullable
as int,trackIndex: null == trackIndex ? _self.trackIndex : trackIndex // ignore: cast_nullable_to_non_nullable
as int,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,artist: null == artist ? _self.artist : artist // ignore: cast_nullable_to_non_nullable
as String,album: null == album ? _self.album : album // ignore: cast_nullable_to_non_nullable
as String,thumbPath: freezed == thumbPath ? _self.thumbPath : thumbPath // ignore: cast_nullable_to_non_nullable
as String?,format: null == format ? _self.format : format // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PlayerEvent_Ended extends PlayerEvent {
  const PlayerEvent_Ended(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Ended);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PlayerEvent.ended()';
}


}




/// @nodoc


class PlayerEvent_Error extends PlayerEvent {
  const PlayerEvent_Error({required this.message}): super._();
  

 final  String message;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_ErrorCopyWith<PlayerEvent_Error> get copyWith => _$PlayerEvent_ErrorCopyWithImpl<PlayerEvent_Error>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Error&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'PlayerEvent.error(message: $message)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_ErrorCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_ErrorCopyWith(PlayerEvent_Error value, $Res Function(PlayerEvent_Error) _then) = _$PlayerEvent_ErrorCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$PlayerEvent_ErrorCopyWithImpl<$Res>
    implements $PlayerEvent_ErrorCopyWith<$Res> {
  _$PlayerEvent_ErrorCopyWithImpl(this._self, this._then);

  final PlayerEvent_Error _self;
  final $Res Function(PlayerEvent_Error) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(PlayerEvent_Error(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PlayerEvent_Window extends PlayerEvent {
  const PlayerEvent_Window({required this.action}): super._();
  

 final  String action;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PlayerEvent_WindowCopyWith<PlayerEvent_Window> get copyWith => _$PlayerEvent_WindowCopyWithImpl<PlayerEvent_Window>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PlayerEvent_Window&&(identical(other.action, action) || other.action == action));
}


@override
int get hashCode {
    return Object.hash(runtimeType,action);
}

@override
String toString() {
    return 'PlayerEvent.window(action: $action)';
}


}

/// @nodoc
abstract mixin class $PlayerEvent_WindowCopyWith<$Res> implements $PlayerEventCopyWith<$Res> {
  factory $PlayerEvent_WindowCopyWith(PlayerEvent_Window value, $Res Function(PlayerEvent_Window) _then) = _$PlayerEvent_WindowCopyWithImpl;
@useResult
$Res call({
 String action
});




}
/// @nodoc
class _$PlayerEvent_WindowCopyWithImpl<$Res>
    implements $PlayerEvent_WindowCopyWith<$Res> {
  _$PlayerEvent_WindowCopyWithImpl(this._self, this._then);

  final PlayerEvent_Window _self;
  final $Res Function(PlayerEvent_Window) _then;

/// Create a copy of PlayerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? action = null,}) {
  return _then(PlayerEvent_Window(
action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
