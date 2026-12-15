package survarium.upgrade
{
   import flash.display.GradientType;
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Matrix;

   // A schematic at menu scale. The game draws the actual material and bloom in first person.
   public class ReticlePreview extends Sprite
   {
      private var mark:Shape = new Shape();

      public function ReticlePreview()
      {
         super();
         mouseEnabled = mouseChildren = false;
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

      public function show(choice:ReticleChoice) : void
      {
         var g:Graphics = mark.graphics;
         var pattern:String = choice.patternName;
         var colour:uint = choice.colourName == "green" ? 0x71FF57 : (choice.colourName == "blue" ? 0x55A5FF : 0xFF5047);
         var light:Number = choice.value(ReticleChoice.BRIGHTNESS) / ReticleChoice.BRIGHTNESS_MAX;
         mark.alpha = 0.35 + light * 0.65;
         mark.scaleX = mark.scaleY = 1 - 0.6 * choice.value(ReticleChoice.SIZE) / Math.max(1,choice.count(ReticleChoice.SIZE) - 1);
         g.clear();
         g.lineStyle(2.5 + light * 1.5,colour);
         switch(pattern)
         {
            case "eotech_ring":
               g.drawCircle(0,0,25);
               cross(g,25,36);
               break;
            case "eotech_xr308":
               cross(g,15,25);
               g.lineStyle();
               g.beginFill(colour);
               for(var i:int = 0; i < 4; i++)
               {
                  g.drawCircle(0,i * 16 - 16,2.5);
                  if(i > 0)
                  {
                     g.drawRect(i == 2 ? -17 : 9,i * 16 - 18,8,4);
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
               var top:int = pattern == "cobra_tick" ? -10 : 10;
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
               g.moveTo(0,-18);
               g.lineTo(17,12);
               g.lineTo(-17,12);
               g.lineTo(0,-18);
               g.endFill();
               return;
         }
         g.lineStyle();
         g.beginFill(colour);
         g.drawCircle(0,0,pattern == "dot" ? 7 : 3.5);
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
