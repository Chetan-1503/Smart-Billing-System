import 'package:http/http.dart' as http;
import 'dart:convert';

import '../../core/api_client.dart';

/// Minimal JWT session for the mobile worker.
/// Credentials can be supplied via --dart-define:
///   flutter run --dart-define=API_BASE=http://192.168.1.10:8000 \
///               --dart-define=SMART_USER=warehouse --dart-define=SMART_PASS=secret
class MobileAuth {
  MobileAuth._();

  static const _username = String.fromEnvironment('SMART_USER', defaultValue: 'admin');
  static const _password = String.fromEnvironment('SMART_PASS', defaultValue: 'admin123');

  static String? accessToken;

  static bool get isLoggedIn => accessToken != null;

  /// JSON headers carrying the cached bearer token when present.
  static Map<String, String> authHeaders() => {
        'Content-Type': 'application/json',
        if (accessToken != null) 'Authorization': 'Bearer $accessToken',
      };

  /// Logs in and caches the access token. Returns true on success.
  static Future<bool> login() async {
    try {
      final response = await http.post(
        Uri.parse('${ApiClient.baseUrl}/auth/login'),
        headers: const {'Content-Type': 'application/json'},
        body: jsonEncode({'username': _username, 'password': _password}),
      ).timeout(const Duration(seconds: 8));

      if (response.statusCode != 200) {
        return false;
      }
      final body = jsonDecode(response.body) as Map<String, dynamic>;
      accessToken = body['access_token'] as String?;
      return accessToken != null;
    } catch (_) {
      return false;
    }
  }

  /// Guarantees a token when possible; safe to call before every batch.
  static Future<bool> ensureLoggedIn() async {
    if (isLoggedIn) {
      return true;
    }
    return login();
  }

  static void logout() {
    accessToken = null;
  }
}
