import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'api_client.dart';
import 'session.dart';

class AuthState extends ChangeNotifier {
  AuthState(this.api) {
    Session.onRenewed = _save;
  }

  final ApiClient api;

  String? _username;
  String? _role;

  String? get username => _username;
  String? get role => _role;
  bool get isLoggedIn => Session.isActive;

  Future<void> restore() async {
    final prefs = await SharedPreferences.getInstance();
    Session.accessToken = prefs.getString('token');
    Session.refreshToken = prefs.getString('refresh_token');
    _username = prefs.getString('username');
    _role = prefs.getString('role');
    notifyListeners();
  }

  Future<void> login(String username, String password) async {
    final result = await api.login(username, password);
    Session.accessToken = result.accessToken;
    Session.refreshToken = result.refreshToken;
    _username = result.username;
    _role = result.role;
    await _save();
    notifyListeners();
  }

  Future<void> logout() async {
    Session.clear();
    _username = null;
    _role = null;
    await _save();
    notifyListeners();
  }

  Future<void> _save() async {
    final prefs = await SharedPreferences.getInstance();
    final values = {
      'token': Session.accessToken,
      'refresh_token': Session.refreshToken,
      'username': _username,
      'role': _role,
    };
    for (final MapEntry(:key, :value) in values.entries) {
      if (value == null) {
        await prefs.remove(key);
      } else {
        await prefs.setString(key, value);
      }
    }
  }
}
