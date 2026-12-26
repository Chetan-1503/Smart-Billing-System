import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

/// The signed-in session, shared by the app's screens and the background
/// sync worker. The app never contains a username or password of its own.
class Session {
  Session._();

  static String? accessToken;
  static String? refreshToken;

  /// Called after a renewal so the new token can be saved.
  static Future<void> Function()? onRenewed;

  static bool get isActive => accessToken != null;

  static Map<String, String> headers() => {
    'Content-Type': 'application/json',
    if (accessToken != null) 'Authorization': 'Bearer $accessToken',
  };

  /// Run [request]; if the access token has expired, renew it and try once more.
  static Future<http.Response> send(
    String baseUrl,
    Future<http.Response> Function(Map<String, String> headers) request,
  ) async {
    final response = await request(headers());
    if (response.statusCode != 401 || !await _renew(baseUrl)) {
      return response;
    }
    return request(headers());
  }

  static Future<bool> _renew(String baseUrl) async {
    final token = refreshToken;
    if (token == null) {
      return false;
    }
    final response = await http
        .post(
          Uri.parse('$baseUrl/auth/refresh'),
          headers: const {'Content-Type': 'application/json'},
          body: jsonEncode({'refresh_token': token}),
        )
        .timeout(const Duration(seconds: 8));
    if (response.statusCode != 200) {
      return false;
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    accessToken = body['access_token'] as String?;
    await onRenewed?.call();
    return accessToken != null;
  }

  static void clear() {
    accessToken = null;
    refreshToken = null;
  }
}
