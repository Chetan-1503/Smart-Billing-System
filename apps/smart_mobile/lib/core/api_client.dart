import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import 'models.dart';

class ApiException implements Exception {
  final int statusCode;
  final String message;
  ApiException(this.statusCode, this.message);

  @override
  String toString() => 'ApiException($statusCode): $message';
}

class ApiClient {
  static const String _overrideBase = String.fromEnvironment('API_BASE');

  static String get baseUrl {
    if (_overrideBase.isNotEmpty) return _overrideBase;
    if (!kIsWeb && defaultTargetPlatform == TargetPlatform.android) {
      return 'http://10.0.2.2:8000';
    }
    return 'http://127.0.0.1:8000';
  }

  String? accessToken;

  Map<String, String> get _headers => {
        'Content-Type': 'application/json',
        if (accessToken != null) 'Authorization': 'Bearer $accessToken',
      };

  dynamic _decode(http.Response res) {
    final body = jsonDecode(utf8.decode(res.bodyBytes));
    if (res.statusCode >= 200 && res.statusCode < 300) {
      return body is Map<String, dynamic> ? body['data'] : body;
    }
    final message = body is Map<String, dynamic>
        ? (body['error'] is Map<String, dynamic> ? body['error']['message'] : body['message'])
        : null;
    throw ApiException(res.statusCode, message?.toString() ?? 'HTTP ${res.statusCode}');
  }

  Future<LoginResult> login(String username, String password) async {
    final res = await http.post(
      Uri.parse('$baseUrl/auth/login'),
      headers: _headers,
      body: jsonEncode({'username': username, 'password': password}),
    );
    final body = jsonDecode(utf8.decode(res.bodyBytes));
    if (res.statusCode >= 200 && res.statusCode < 300) {
      final token = LoginResult.fromJson(body as Map<String, dynamic>);
      accessToken = token.accessToken;
      return token;
    }
    throw ApiException(res.statusCode, (body['message'] as String?) ?? 'Login failed');
  }

  Future<List<Product>> getProducts() async {
    final res = await http.get(Uri.parse('$baseUrl/products'), headers: _headers);
    final data = _decode(res) as List<dynamic>;
    return data.map((e) => Product.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<Product> getProductByBarcode(String barcode) async {
    final res = await http.get(
      Uri.parse('$baseUrl/products/barcode/${Uri.encodeComponent(barcode)}'),
      headers: _headers,
    );
    return Product.fromJson(_decode(res) as Map<String, dynamic>);
  }

  Future<List<InventoryRow>> getInventory() async {
    final res = await http.get(Uri.parse('$baseUrl/inventory'), headers: _headers);
    final data = _decode(res) as List<dynamic>;
    return data.map((e) => InventoryRow.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<InventoryAdjustResult> adjustStock(
    String productId,
    int qty,
    String reason,
    String adjustedBy,
  ) async {
    final res = await http.post(
      Uri.parse('$baseUrl/inventory/adjust'),
      headers: _headers,
      body: jsonEncode({
        'product_id': productId,
        'adjustment_qty': qty,
        'reason': reason,
        'adjusted_by': adjustedBy,
      }),
    );
    return InventoryAdjustResult.fromJson(_decode(res) as Map<String, dynamic>);
  }

  Future<List<Purchase>> getPurchases() async {
    final res = await http.get(Uri.parse('$baseUrl/purchases'), headers: _headers);
    final data = _decode(res) as List<dynamic>;
    return data.map((e) => Purchase.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<Map<String, dynamic>> receivePurchase(String purchaseId) async {
    final res = await http.post(
      Uri.parse('$baseUrl/purchases/$purchaseId/receive'),
      headers: _headers,
      body: '{}',
    );
    return _decode(res) as Map<String, dynamic>;
  }

  Future<List<Supplier>> getSuppliers() async {
    final res = await http.get(Uri.parse('$baseUrl/suppliers'), headers: _headers);
    final data = _decode(res) as List<dynamic>;
    return data.map((e) => Supplier.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<List<SalesReportRow>> getSalesReport({String? from, String? to}) async {
    final params = <String, String>{
      // ignore: use_null_aware_elements
      if (from != null) 'from': from,
      // ignore: use_null_aware_elements
      if (to != null) 'to': to,
    };
    final uri = Uri.parse('$baseUrl/reports/sales').replace(queryParameters: params.isEmpty ? null : params);
    final res = await http.get(uri, headers: _headers);
    final data = _decode(res) as List<dynamic>;
    return data.map((e) => SalesReportRow.fromJson(e as Map<String, dynamic>)).toList();
  }
}