package survarium.upgrade
{
   import flash.display.DisplayObjectContainer;
   import flash.display.GradientType;
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Matrix;

   // A schematic at menu scale. The game draws the actual material and bloom in first person.
   public class ReticlePreview extends Sprite
   {
      private var mark:Shape = new Shape();

      // Recycled tiles, slots and hover cards keep one mouse-transparent lens per
      // position. The compact drawing has a minimum stroke and size at small UI scales.
      public static function badge(owner:DisplayObjectContainer, choice:ReticleChoice, x:Number, y:Number, diameter:Number, id:String = "reticleBadge") : void
      {
         var lens:ReticlePreview = owner.getChildByName(id) as ReticlePreview;
         if(!choice)
         {
            if(lens)
            {
               owner.removeChild(lens);
            }
            return;
         }
         if(!lens)
         {
            lens = new ReticlePreview();
            lens.name = id;
            owner.addChild(lens);
         }
         lens.x = x;
         lens.y = y;
         lens.scaleX = lens.scaleY = diameter / 114;
         lens.show(choice,true);
      }

      public function ReticlePreview(glassVisible:Boolean = true)
      {
         super();
         mouseEnabled = mouseChildren = false;
         if(!glassVisible)
         {
            addChild(mark);
            return;
         }
         var glass:Matrix = new Matrix();
         glass.createGradientBox(106,106,0,-53,-53);
         graphics.lineStyle(2,0x40525B);
         graphics.beginFill(0x080D11);
         graphics.drawCircle(0,0,56);
         graphics.endFill();
         graphics.lineStyle(1,0x233640);
         graphics.beginGradientFill(GradientType.RADIAL,[0x20323A,0x0B1419],[1,1],[0,255],glass);
         graphics.drawCircle(0,0,51);
         graphics.endFill();
         addChild(mark);
      }

      public static function swatch(choice:ReticleChoice) : uint
      {
         switch(choice.colourName)
         {
            case "green": return 0x71FF57;
            case "blue": return 0x55A5FF;
            case "yellow": return 0xFFEC4B;
            case "orange": return 0xFF9438;
            case "cyan": return 0x42F5FF;
            case "magenta": return 0xFF57F2;
            case "white": return 0xFFFFFF;
         }
         return 0xFF5047;
      }

      public function show(choice:ReticleChoice, compact:Boolean = false) : void
      {
         var g:Graphics = mark.graphics;
         var pattern:String = choice.patternName;
         var colour:uint = swatch(choice);
         var light:Number = choice.value(ReticleChoice.BRIGHTNESS) / ReticleChoice.BRIGHTNESS_MAX;
         mark.alpha = compact ? 0.72 + light * 0.28 : 0.35 + light * 0.65;
         var size:Number = choice.value(ReticleChoice.SIZE) / Math.max(1,choice.count(ReticleChoice.SIZE) - 1);
         mark.scaleX = mark.scaleY = compact ? 1.09 - 0.28 * size : 1 - 0.6 * size;
         g.clear();
         g.lineStyle(compact ? 8 : 2.5 + light * 1.5,colour);
         switch(pattern)
         {
            case "eotech_ring":
               g.drawCircle(0,0,25);
               cross(g,25,36);
               break;
            case "eotech_xr308":
               // The short ticks flank the first dot. Leave the lower dots
               // separate, with the three side marks alternating right/left.
               g.lineStyle(compact ? 6 : 3,colour);
               g.moveTo(-26,-13);
               g.lineTo(-14,-13);
               g.moveTo(14,-13);
               g.lineTo(26,-13);
               g.moveTo(0,-39);
               g.lineTo(0,-27);
               g.lineStyle();
               g.beginFill(colour);
               for(var i:int = 0; i < 4; i++)
               {
                  var y0:Number = i * 16 - 13;
                  g.drawCircle(0,y0,compact ? 4.5 : 2.5);
                  if(i > 0)
                  {
                     g.drawRect(i == 2 ? -23 : 12,y0 - 2.5,i == 3 ? 16 : 11,5);
                  }
               }
               g.endFill();
               return;
            case "ncstar_starburst":
               g.drawCircle(0,0,23);
               break;
            case "ncstar_bullseye":
               g.drawCircle(0,0,18);
               cross(g,18,40);
               break;
            case "ncstar_cross":
               cross(g,16,40);
               break;
            case "cobra_cross":
               cross(g,10,35,false);
               return;
            case "cobra_tick":
            case "cobra_tick_dot":
               var top:int = pattern == "cobra_tick" ? -10 : (compact ? 14 : 10);
               g.moveTo(-23,top + 19);
               g.lineTo(0,top);
               g.lineTo(23,top + 19);
               if(pattern == "cobra_tick")
               {
                  return;
               }
               break;
            case "dppro_triangle":
               g.lineStyle();
               g.beginFill(colour);
               var radius:int = compact ? 28 : 18;
               // Keep the original height, with equal margins in the menu lens.
               var halfHeight:Number = 0.84 * radius;
               g.moveTo(0,-halfHeight);
               g.lineTo(radius,halfHeight);
               g.lineTo(-radius,halfHeight);
               g.lineTo(0,-halfHeight);
               g.endFill();
               return;
         }
         g.lineStyle();
         g.beginFill(colour);
         g.drawCircle(0,0,pattern == "dot" ? (compact ? 6 : 3) : (compact ? 5 : 3.5));
         g.endFill();
      }

      private static function cross(g:Graphics, inner:Number, outer:Number, up:Boolean = true) : void
      {
         g.moveTo(-outer,0);
         g.lineTo(-inner,0);
         g.moveTo(inner,0);
         g.lineTo(outer,0);
         g.moveTo(0,inner);
         g.lineTo(0,outer);
         if(up)
         {
            g.moveTo(0,-inner);
            g.lineTo(0,-outer);
         }
      }
   }
}
