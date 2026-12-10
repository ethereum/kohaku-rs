import 'package:kohaku_tornadocash/kohaku_tornadocash.dart';
import 'package:test/test.dart';

void main() {
  test('hex without the 0x prefix in Note throws', () {
    final secret = '0x${'00' * 31}';

    expect(
      () => Note(nullifier: '00' * 31, secret: secret),
      throwsA(
        isA<UniffiInternalError>().having(
          (error) => error.errorCode,
          'errorCode',
          UniffiInternalError.rustPanic,
        ),
      ),
    );
  });
}
