import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'api_client.dart';

class AuthState extends ChangeNotifier {
  final ApiClient api;

  String? _token;
  String? _username;
  String? _role;

  String? get token => _token;
  String? get username => _username;
  String? get role => _role;
  bool get isLoggedIn => _token != null;

  AuthState(this.api);

  Future<void> restore() async {
    final prefs = await SharedPreferences.getInstance();
    _token = prefs.getString('token');
    _username = prefs.getString('username');
    _role = prefs.getString('role');
    if (_token != null) api.accessToken = _token;
    notifyListeners();
  }

  Future<void> login(String username, String password) async {
    final result = await api.login(username, password);
    _token = result.accessToken;
    _username = result.username;
    _role = result.role;
    api.accessToken = result.accessToken;

    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('token', result.accessToken);
    await prefs.setString('username', result.username);
    await prefs.setString('role', result.role);
    notifyListeners();
  }

  Future<void> logout() async {
    _token = null;
    _username = null;
    _role = null;
    api.accessToken = null;
    final prefs = await SharedPreferences.getInstance();
    await prefs.remove('token');
    await prefs.remove('username');
    await prefs.remove('role');
    notifyListeners();
  }
}