package survarium.data
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.PixelSnapping;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   import flash.utils.Dictionary;
   import survarium.core.Icon;
   
   public class IconContainer
   {
      
      protected static var _ids:Dictionary = new Dictionary();
      
      protected var _icons:Array;
      
      public function IconContainer(param1:String, param2:uint, param3:uint, param4:BitmapData, param5:Boolean = false, param6:uint = 0, param7:uint = 0, param8:uint = 0, param9:Boolean = true)
      {
         var times:int;
         var columns:int;
         var rows:int;
         var create_icon:Function;
         var baseTexture:BitmapData = null;
         var r:uint = 0;
         var c:uint = 0;
         var name:String = param1;
         var iconW:uint = param2;
         var iconH:uint = param3;
         var iconBitmap:BitmapData = param4;
         var vertical:Boolean = param5;
         var count:uint = param6;
         var stepH:uint = param7;
         var stepV:uint = param8;
         var atStart:Boolean = param9;
         this._icons = new Array();
         super();
         create_icon = function(param1:int, param2:int, param3:Boolean):void
         {
            var _loc4_:BitmapData = new BitmapData(iconW,iconH,true,0);
            var _loc5_:Matrix = new Matrix();
            if(param3)
            {
               _loc5_.translate(-(iconW + stepH) * param1 - stepH,-(iconH + stepV) * param2 - stepV);
            }
            else
            {
               _loc5_.translate(-(iconW + stepH) * param1,-(iconH + stepV) * param2);
            }
            _loc4_.draw(baseTexture,_loc5_,null,null,new Rectangle(0,0,iconW,iconH));
            _icons.push(_loc4_);
         };
         _ids[name] = this;
         times = -1;
         if(count)
         {
            times = int(count);
         }
         baseTexture = iconBitmap;
         columns = Math.floor(baseTexture.width / (iconW + stepH));
         rows = Math.floor(baseTexture.height / (iconH + stepV));
         if(!vertical)
         {
            r = 0;
            while(r < rows)
            {
               c = 0;
               while(c < columns)
               {
                  create_icon(c,r,atStart);
                  if(--times == 0)
                  {
                     return;
                  }
                  c++;
               }
               r++;
            }
         }
         else
         {
            c = 0;
            while(c < columns)
            {
               r = 0;
               while(r < rows)
               {
                  create_icon(c,r,atStart);
                  if(--times == 0)
                  {
                     return;
                  }
                  r++;
               }
               c++;
            }
         }
      }
      
      public static function getInstance(param1:String) : IconContainer
      {
         return _ids[param1];
      }
      
      public function getIcon(param1:uint) : Icon
      {
         var _loc2_:Bitmap = new Bitmap(this._icons[param1],PixelSnapping.ALWAYS);
         _loc2_.smoothing = true;
         var _loc3_:Icon = new Icon();
         _loc3_.loadImage(_loc2_);
         return _loc3_;
      }
      
      public function toString() : String
      {
         return "[IconContainer]";
      }
   }
}

