external function printf(str: string, ...): int;

public function test(a: int): void {}

public function main(): int {
    const int a  = 30;
    while (a == 30) {
        printf("Hello");
    }
    
    test(24.2);

    return 0;
}