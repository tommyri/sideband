// What people can be asked to draw. Change it as you like: one word or a few
// between the commas. Keep at least twenty, so there is something to choose from.
export const WORDS = `
airplane, alarm clock, anchor, ant, apple, apron, astronaut, avocado,
backpack, bagpipes, ballerina, balloon, banana, bandage, barbecue, bat, bathtub, beach, bear, beard, bee, bicycle, binoculars, birdhouse, birthday cake, boomerang, bow tie, bowling, bridge, broccoli, broom, bucket, bus, butterfly,
cactus, camel, camera, campfire, candle, canoe, carrot, castle, caterpillar, chair, cheese, cherry, chess, chicken, chimney, church, clown, cobweb, coconut, compass, computer, cow, cowboy, crab, crocodile, crown, cupcake, curtains,
desert, diamond, dinosaur, diving board, doctor, dog, dolphin, donkey, donut, dragon, drawbridge, drum, duck,
eagle, earring, earthquake, egg, electric guitar, elephant, elevator, engagement ring, envelope, escalator, eyebrow,
feather, fence, ferris wheel, fire engine, firework, fishing, flamingo, flashlight, flute, fountain, fox, french fries, frog, frying pan,
garden gnome, ghost, giraffe, glasses, glove, goat, grapes, grasshopper, graveyard, guitar,
hair dryer, hamburger, hammer, hammock, handcuffs, hedgehog, helicopter, high heels, hockey, honey, horse, hot air balloon, hot dog, hourglass,
ice cream, ice skates, igloo, iron, island,
jellyfish, juggler, jump rope,
kangaroo, kettle, keyhole, king, kite, knight, koala,
ladder, ladybug, lamp, lawn mower, leaf, lemon, library, lighthouse, lightning, lion, lipstick, lobster, lollipop,
magnet, mailbox, mermaid, microphone, microwave, milk, mirror, mole, monkey, moose, mosquito, motorcycle, mountain, mousetrap, mummy, mushroom,
necklace, nest, ninja, northern lights,
octopus, onion, orchestra, ostrich, owl,
paintbrush, palm tree, pancakes, panda, parachute, parrot, peacock, penguin, piano, picnic, pig, pillow, pineapple, pirate, pizza, polar bear, popcorn, pumpkin, puzzle, pyramid,
rabbit, radio, rain, rainbow, reindeer, robot, rocket, roller coaster, roller skates, rose, rubber duck,
sailboat, sandcastle, sandwich, saxophone, scarecrow, scarf, scissors, scorpion, seahorse, shark, sheep, shower, skateboard, skeleton, skiing, sleeping bag, slide, slingshot, snail, snake, snowflake, snowman, soap, sock, spaceship, spider, squirrel, stairs, stapler, starfish, strawberry, submarine, suitcase, sunflower, surfing, swan, swimming pool, swing,
taco, teapot, telescope, tent, tiger, toaster, toilet, tooth fairy, toothbrush, tornado, tractor, traffic light, train, treasure chest, treehouse, trophy, trumpet, tug of war, turtle, typewriter,
umbrella, unicorn, vacuum cleaner, vampire, violin, volcano,
waffle, walrus, washing machine, watermelon, waterfall, whale, wheelbarrow, whistle, windmill, witch, wizard, wolf, yo-yo, zebra, zipper
`.split(',').map((word) => word.trim()).filter((word) => word)
