package survarium.tiled
{
   import flash.display.BitmapData;
   import flash.display.Sprite;
   import flash.geom.Matrix;
   
   public class TiledBitmap extends Sprite
   {
      
      protected var _tx:BitmapData;
      
      protected var _w:int;
      
      protected var _h:int;
      
      public function TiledBitmap(param1:BitmapData, param2:int, param3:int)
      {
         super();
         this._tx = param1;
         this._w = param2;
         this._h = param3;
         var _loc4_:Matrix = new Matrix();
         if(parent)
         {
            _loc4_.scale(1 / parent.scaleX,1 / parent.scaleX);
         }
         graphics.beginBitmapFill(this._tx,_loc4_);
         graphics.drawRect(0,0,this._w,this._h);
         graphics.endFill();
      }
      
      public function fill(param1:BitmapData, param2:int, param3:int) : *
      {
         this._tx = param1;
         this._w = param2;
         this._h = param3;
         graphics.clear();
         graphics.beginBitmapFill(this._tx);
         graphics.drawRect(0,0,param2,param3);
         graphics.endFill();
      }
      
      public function refill(param1:Number, param2:Number) : *
      {
         graphics.clear();
         var _loc3_:Matrix = new Matrix();
         _loc3_.scale(1 / param1,1 / param2);
         graphics.beginBitmapFill(this._tx,_loc3_);
         graphics.drawRect(0,0,this._w,this._h);
         graphics.endFill();
      }
   }
}

