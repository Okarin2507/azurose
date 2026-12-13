// import 'ignored_line.dart';
/* import 'ignored_block.dart'; */
import 'package:azurose/core/util/format.dart';

const String url = 'https://example.com/a//b'; // trailing comment
const String sql = "select ';' -- not a directive"; // quote inside a string
const String notDirective = 'const x = 1; import "relative_inside_string.dart";';
