external function printf(str: string, ...): int;
import test::hello;

public function test(a: int): void {
    return;
}

public function main(): int {
    const int a = 30;
    while (a == 30) {
        printf("Hello");
    }
    
    hello();
    test(24);

    return 2343;
}